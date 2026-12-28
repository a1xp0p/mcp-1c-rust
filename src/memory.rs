//! При отсутствии явного разрешения каталог заметок не открывается.
//! Запись добавляет новую карточку, удаление требует точного UUID в выбранной области.
use crate::*;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
pub struct Store {
    root: PathBuf,
    scope: String,
    pub write: bool,
}
impl Store {
    pub fn open(path: &Path, id: &str, write: bool) -> Result<Self> {
        if id.trim().is_empty() {
            return Err("Укажите стабильный --memory-id".into());
        }
        if write {
            fs::create_dir_all(path).map_err(|_| "Не удалось создать каталог памяти")?
        }
        let root = path.canonicalize().map_err(|_| "Нет каталога памяти")?;
        if root.parent().is_none() || !root.is_dir() {
            return Err("Нужен отдельный каталог памяти".into());
        }
        Ok(Self {
            root,
            scope: format!(
                "notes-{}",
                Sha256::digest(id.as_bytes())
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            ),
            write,
        })
    }
    pub fn tools(&self) -> Vec<Value> {
        let mut out = vec![];
        for (tool, desc, required) in [
            (
                "memory_search",
                "Чтение карточек. scope notes для базы, templates для всех баз",
                vec!["scope"],
            ),
            (
                "memory_add",
                "Новая карточка. Для templates укажите kind bsl или query",
                vec!["scope", "title", "text"],
            ),
            (
                "memory_remove",
                "Удаление по UUID в указанной области",
                vec!["scope", "id"],
            ),
        ] {
            if !self.write && tool != "memory_search" {
                continue;
            }
            let mut props = json!({"scope":{"type":"string","enum":["notes","templates"]}});
            let fields = match tool {
                "memory_search" => "id query",
                "memory_add" => "title text kind",
                _ => "id",
            };
            for k in fields.split_whitespace() {
                props[k] = json!({"type":"string"})
            }
            if tool == "memory_add" {
                props["tags"] = json!({"type":"array","items":{"type":"string"}})
            }
            if tool == "memory_search" {
                props["offset"] = json!({"type":"integer","minimum":0});
                props["limit"] = json!({"type":"integer","minimum":1,"maximum":1000})
            }
            out.push(json!({"name":tool,"description":desc,"inputSchema":{"type":"object","required":required,"properties":props,"additionalProperties":false}}));
        }
        out
    }
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let scope = match a["scope"].as_str() {
            Some("templates") => "templates",
            Some("notes") => &self.scope,
            _ => return Err("Укажите notes или templates".into()),
        };
        let dir = self.root.join(scope);
        if name != "memory_search" && !self.write {
            return Err("Память открыта для чтения".into());
        }
        if name == "memory_add" && !dir.exists() {
            fs::create_dir(&dir).map_err(|_| "Не удалось создать раздел")?
        }
        if name == "memory_search" && !dir.exists() {
            return Ok(json!({"rows":[],"total":0}));
        }
        if !dir.canonicalize().is_ok_and(|d| d == dir) {
            return Err("Проверьте раздел памяти".into());
        }
        let id = a["id"]
            .as_str()
            .map(uuid::Uuid::parse_str)
            .transpose()
            .map_err(|_| "Некорректный UUID")?;
        if name == "memory_add" {
            if scope == "templates" && !matches!(a["kind"].as_str(), Some("query" | "bsl")) {
                return Err("Укажите kind bsl или query".into());
            }
            let id = uuid::Uuid::new_v4().to_string();
            let mut row = a.clone();
            row["id"] = json!(id);
            row["created"] = json!(time::OffsetDateTime::now_utc().unix_timestamp());
            let data = row.to_string();
            if data.len() > 131072 {
                return Err("Карточка больше 128 КиБ".into());
            }
            let tmp = dir.join(format!("{id}.tmp"));
            let mut file = fs::File::create_new(&tmp).map_err(|_| "Не удалось создать карточку")?;
            file.write_all(data.as_bytes())
                .and_then(|_| file.sync_all())
                .map_err(|_| "Не удалось записать карточку")?;
            drop(file);
            fs::rename(tmp, dir.join(format!("{id}.json")))
                .map_err(|_| "Не удалось сохранить карточку")?;
            return Ok(json!({"id":id}));
        }
        if name == "memory_remove" {
            let path = dir.join(format!("{}.json", id.ok_or("Укажите id")?));
            if !path.canonicalize().is_ok_and(|p| p == path) {
                return Err("Не найдена карточка".into());
            }
            fs::remove_file(path).map_err(|_| "Не удалось удалить карточку")?;
            return Ok(json!({"deleted":true}));
        }
        let q = a["query"].as_str().unwrap_or("").to_lowercase();
        let mut rows = vec![];
        for e in fs::read_dir(dir).map_err(|_| "Ошибка чтения памяти")? {
            let path = e.map_err(|_| "Ошибка пути")?.path();
            let Some(uid) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| uuid::Uuid::parse_str(s).ok())
            else {
                continue;
            };
            if path.extension().is_none_or(|e| e != "json") || id.is_some_and(|k| k != uid) {
                continue;
            }
            let text = dump::read(&path)?;
            let row: Value = serde_json::from_str(&text).map_err(|_| "Повреждена карточка")?;
            let hay = format!("{} {} {}", row["title"], row["text"], row["tags"]).to_lowercase();
            if q.split_whitespace().all(|term| hay.contains(term)) {
                rows.push(row)
            }
        }
        rows.sort_by_cached_key(|r| {
            std::cmp::Reverse((r["created"].as_i64(), r["id"].to_string()))
        });
        let offset = a["offset"].as_u64().unwrap_or(0) as usize;
        let limit = a["limit"].as_u64().unwrap_or(10) as usize;
        Ok(
            json!({"total":rows.len(),"rows":rows.into_iter().skip(offset).take(limit).collect::<Vec<_>>()}),
        )
    }
}
