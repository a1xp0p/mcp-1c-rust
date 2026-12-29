//! Optional local cache. Only the operator can choose the directory.
use crate::*;
use rusqlite::{Connection as Db, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Mutex};

pub struct Cache {
    db: Mutex<Db>,
    pub reused: usize,
}
fn err(e: rusqlite::Error) -> String {
    format!("SQLite: {e}")
}
impl Cache {
    pub fn open(root: &Path, dir: &Path) -> Result<Self> {
        if !dir.is_absolute() {
            return Err("MCP_1C_INDEX_DIR должен быть абсолютным".into());
        }
        std::fs::create_dir_all(dir).map_err(|_| "Нет каталога индекса")?;
        let dir = dir.canonicalize().map_err(|_| "Нет каталога индекса")?;
        if dir.starts_with(root) {
            return Err("Храните индекс вне выгрузки".into());
        }
        let key = Sha256::digest(root.as_os_str().as_encoded_bytes());
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        let db = Db::open(dir.join(format!("v2-{hex}.sqlite"))).map_err(err)?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS parts(id INTEGER PRIMARY KEY,path TEXT UNIQUE,hash BLOB,data TEXT);
 CREATE VIRTUAL TABLE IF NOT EXISTS code USING fts5(body);
 BEGIN IMMEDIATE; CREATE TEMP TABLE seen(id INTEGER PRIMARY KEY);",
        )
        .map_err(err)?;
        Ok(Self {
            db: Mutex::new(db),
            reused: 0,
        })
    }
    fn db(&self) -> Result<std::sync::MutexGuard<'_, Db>> {
        self.db.lock().map_err(|_| "Индекс занят".into())
    }
    pub fn load<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        hash: &[u8],
    ) -> Result<Option<T>> {
        let db = self.db()?;
        let row: Option<(i64, String)> = db
            .query_row(
                "SELECT id,data FROM parts WHERE path=? AND hash=?",
                params![path, hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?;
        if let Some((id, data)) = row
            && let Ok(v) = serde_json::from_str(&data)
        {
            db.execute("INSERT INTO seen VALUES(?)", [id])
                .map_err(err)?;
            return Ok(Some(v));
        }
        Ok(None)
    }
    pub fn save(
        &self,
        path: &str,
        hash: &[u8],
        data: &impl serde::Serialize,
        body: Option<&str>,
    ) -> Result<()> {
        let db = self.db()?;
        let id:i64=db.query_row("INSERT INTO parts(path,hash,data) VALUES(?,?,?) ON CONFLICT(path) DO UPDATE SET hash=excluded.hash,data=excluded.data RETURNING id",params![path,hash,serde_json::to_string(data).map_err(|_|"Ошибка сериализации")?],|r|r.get(0)).map_err(err)?;
        db.execute("INSERT INTO seen VALUES(?)", [id])
            .map_err(err)?;
        if let Some(text) = body {
            db.execute(
                "INSERT OR REPLACE INTO code(rowid,body) VALUES(?,?)",
                params![id, text],
            )
            .map_err(err)?;
        }
        Ok(())
    }
    pub fn bytes(&self) -> Option<i64> {
        self.db()
            .ok()?
            .query_row(
                "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
                [],
                |r| r.get(0),
            )
            .ok()
    }
    pub fn finish(&self) -> Result<()> {
        self.db()?.execute_batch("DELETE FROM code WHERE rowid IN (SELECT id FROM parts WHERE id NOT IN seen);DELETE FROM parts WHERE id NOT IN seen; DROP TABLE seen; COMMIT;").map_err(err)
    }
    pub fn search(&self, a: &Value, allowed: impl Fn(&str) -> bool) -> Result<Value> {
        let q = a["query"].as_str().unwrap_or("").trim();
        if q.is_empty() || q.len() > 1024 {
            return Err("Укажите поисковую фразу до 1024 байт".into());
        }
        let phrase = format!("\"{}\"", q.replace('"', "\"\""));
        let db = self.db()?;
        let mut stmt=db.prepare("SELECT path,snippet(code,0,'[',']','…',24) FROM code JOIN parts ON parts.id=code.rowid WHERE code MATCH ? ORDER BY rank, path").map_err(err)?;
        let mut rows = stmt.query([phrase]).map_err(err)?;
        let mut out = vec![];
        let mut skip = a["offset"].as_u64().unwrap_or(0);
        while let Some(row) = rows.next().map_err(err)? {
            let path: String = row.get(0).map_err(err)?;
            if !allowed(&path) || !search::selected(&path, a) {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            out.push(json!({"path":path,"snippet":row.get::<_,String>(1).map_err(err)?}));
            if out.len() >= a["limit"].as_u64().unwrap_or(50) as usize {
                break;
            }
        }
        Ok(json!(out))
    }
}
