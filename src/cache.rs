//! Optional local cache. Only the operator can choose the directory.
use crate::*;
use rusqlite::{Connection as Db, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::Mutex};

pub struct Cache {
    path: std::path::PathBuf,
    db: Mutex<Db>,
    sections: Option<Mutex<Db>>,
    pub reused: usize,
    pub fast_xml: usize,
    pub fast_modules: usize,
    pub module_errors: Vec<(String, String)>,
}
fn err(path: &Path, e: rusqlite::Error) -> String {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    let hint = if matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)) {
        " Закройте все процессы, использующие индекс. Повреждённый файл индекса и его файлы -wal и -shm можно перенести в отдельную папку или удалить. При следующем запуске индекс восстановится из выгрузки."
    } else {
        ""
    };
    format!("SQLite ({}): {e}.{hint}", path.display())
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
        let path = dir.join(format!("v3-{hex}.sqlite"));
        let db = Db::open(&path).map_err(|e| err(&path, e))?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS parts(id INTEGER PRIMARY KEY,path TEXT UNIQUE,hash BLOB,data TEXT);
 CREATE VIRTUAL TABLE IF NOT EXISTS code USING fts5(body);
 CREATE TABLE IF NOT EXISTS stamps(id INTEGER PRIMARY KEY,stamp TEXT);
 CREATE TRIGGER IF NOT EXISTS invalidate_stamp_update AFTER UPDATE ON parts
 BEGIN DELETE FROM stamps WHERE id=OLD.id; END;
 CREATE TRIGGER IF NOT EXISTS invalidate_stamp_delete AFTER DELETE ON parts
 BEGIN DELETE FROM stamps WHERE id=OLD.id; END;
 CREATE TABLE IF NOT EXISTS graph_modules(id INTEGER PRIMARY KEY,scope TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS declarations(part INTEGER,name TEXT,spelling TEXT,line INTEGER);
 CREATE INDEX IF NOT EXISTS declaration_name ON declarations(name);
 CREATE INDEX IF NOT EXISTS declaration_part ON declarations(part);
 CREATE TRIGGER IF NOT EXISTS clear_graph_update AFTER UPDATE ON parts BEGIN
    DELETE FROM declarations WHERE part=OLD.id;
    DELETE FROM graph_modules WHERE id=OLD.id;
 END;
 CREATE TRIGGER IF NOT EXISTS clear_graph_delete AFTER DELETE ON parts BEGIN
    DELETE FROM declarations WHERE part=OLD.id;
    DELETE FROM graph_modules WHERE id=OLD.id;
 END;
 BEGIN IMMEDIATE; CREATE TEMP TABLE seen(id INTEGER PRIMARY KEY,stamp TEXT);",
        )
        .map_err(|e| err(&path, e))?;
        Ok(Self {
            path,
            db: Mutex::new(db),
            // Основной индекс держит снимок чтения WAL. Ленивую запись изолируем.
            sections: Db::open(dir.join(format!("sections-v1-{hex}.sqlite")))
                .and_then(|db| {
                    db.busy_timeout(std::time::Duration::from_millis(50))?;
                    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
                        CREATE TABLE IF NOT EXISTS sections(
                        path TEXT PRIMARY KEY, hash BLOB, attributes TEXT, tabularParts TEXT, vals TEXT)")?;
                    Ok(Mutex::new(db))
                }).ok(),
            reused: 0,
            fast_xml: 0,
            fast_modules: 0,
            module_errors: vec![],
        })
    }
    pub fn section(&self, path: &str, hash: &[u8; 32], key: &str) -> Option<Value> {
        let column = match key {
            "attributes" => 0,
            "tabularParts" => 1,
            "values" => 2,
            _ => return None,
        };
        let db = self.sections.as_ref()?.lock().ok()?;
        let data: String = db
            .query_row(
                "SELECT attributes,tabularParts,vals FROM sections WHERE path=? AND hash=?",
                params![path, hash],
                |row| row.get(column),
            )
            .ok()?;
        serde_json::from_str::<Value>(&data)
            .ok()
            .filter(Value::is_array)
    }

    pub fn save_sections(&self, path: &str, hash: &[u8; 32], summary: &Value) {
        if let Some(db) = self.sections.as_ref().and_then(|db| db.lock().ok()) {
            let _=db.execute("INSERT OR REPLACE INTO sections(path,hash,attributes,tabularParts,vals) VALUES(?,?,?,?,?)",
                params![path,hash,summary["attributes"].to_string(),summary["tabularParts"].to_string(),summary["values"].to_string()]);
        }
    }

    fn db(&self) -> Result<std::sync::MutexGuard<'_, Db>> {
        self.db.lock().map_err(|_| "Индекс занят".into())
    }
    // Старая база v3 без меток проходит проверку по хешу один раз.
    pub fn unchanged<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        stamp: Option<&str>,
    ) -> Result<Option<([u8; 32], T)>> {
        let Some(stamp) = stamp else { return Ok(None) };
        let db = self.db()?;
        let mut stmt = db
            .prepare_cached(
                "SELECT p.id,p.hash,p.data FROM parts p JOIN stamps s ON p.id=s.id
             WHERE p.path=? AND s.stamp=?",
            )
            .map_err(|e| err(&self.path, e))?;
        let row: Option<(i64, Vec<u8>, String)> = stmt
            .query_row(params![path, stamp], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()
            .map_err(|e| err(&self.path, e))?;
        if let Some((id, hash, data)) = row
            && let Ok(hash) = hash.try_into()
            && let Ok(v) = serde_json::from_str(&data)
        {
            db.prepare_cached("INSERT INTO seen VALUES(?,?)")
                .map_err(|e| err(&self.path, e))?
                .execute(params![id, stamp])
                .map_err(|e| err(&self.path, e))?;
            return Ok(Some((hash, v)));
        }
        Ok(None)
    }
    pub fn load<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        hash: &[u8],
        stamp: Option<&str>,
    ) -> Result<Option<T>> {
        let db = self.db()?;
        let row: Option<(i64, String)> = db
            .query_row(
                "SELECT id,data FROM parts WHERE path=? AND hash=?",
                params![path, hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| err(&self.path, e))?;
        if let Some((id, data)) = row
            && let Ok(v) = serde_json::from_str(&data)
        {
            db.execute("INSERT INTO seen VALUES(?,?)", params![id, stamp])
                .map_err(|e| err(&self.path, e))?;
            return Ok(Some(v));
        }
        Ok(None)
    }
    pub fn save(
        &self,
        path: &str,
        hash: &[u8],
        stamp: Option<&str>,
        data: &impl serde::Serialize,
        body: Option<&str>,
    ) -> Result<i64> {
        let db = self.db()?;
        let id:i64=db.query_row("INSERT INTO parts(path,hash,data) VALUES(?,?,?) ON CONFLICT(path) DO UPDATE SET hash=excluded.hash,data=excluded.data RETURNING id",params![path,hash,serde_json::to_string(data).map_err(|_|"Ошибка сериализации")?],|r|r.get(0)).map_err(|e|err(&self.path,e))?;
        db.execute("INSERT INTO seen VALUES(?,?)", params![id, stamp])
            .map_err(|e| err(&self.path, e))?;
        if let Some(text) = body {
            db.execute(
                "INSERT OR REPLACE INTO code(rowid,body) VALUES(?,?)",
                params![id, text],
            )
            .map_err(|e| err(&self.path, e))?;
        }
        Ok(id)
    }
    pub fn save_module(
        &self,
        path: &str,
        scope: &str,
        stamp: Option<&str>,
        hash: &[u8],
        graph: &analysis::Graph,
        text: &str,
    ) -> Result<()> {
        let id = self.save(path, hash, stamp, graph, Some(text))?;
        self.index_declarations(&*self.db()?, id, scope, graph)
    }
    fn index_declarations(&self, db: &Db, id: i64, scope: &str, g: &analysis::Graph) -> Result<()> {
        db.prepare_cached("INSERT INTO graph_modules VALUES(?,?)")
            .map_err(|e| err(&self.path, e))?
            .execute(params![id, scope])
            .map_err(|e| err(&self.path, e))?;
        let mut insert = db
            .prepare_cached("INSERT INTO declarations VALUES(?,?,?,?)")
            .map_err(|e| err(&self.path, e))?;
        for (name, spelling, line) in g.declarations() {
            insert
                .execute(params![id, name, spelling, line as i64])
                .map_err(|e| err(&self.path, e))?;
        }
        Ok(())
    }

    pub fn reuse_module(
        &self,
        path: &str,
        scope: &str,
        stamp: Option<&str>,
        hash: Option<&[u8]>,
    ) -> Result<bool> {
        if hash.is_none() && stamp.is_none() {
            return Ok(false);
        }
        let db = self.db()?;
        let mut stmt = db
            .prepare_cached(
                "SELECT p.id,m.id IS NOT NULL FROM parts p
             LEFT JOIN stamps s ON s.id=p.id LEFT JOIN graph_modules m ON m.id=p.id
             WHERE p.path=?1 AND ((?2 IS NULL AND s.stamp=?3) OR p.hash=?2)",
            )
            .map_err(|e| err(&self.path, e))?;
        let Some((id, ready)) = stmt
            .query_row(params![path, hash, stamp], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?))
            })
            .optional()
            .map_err(|e| err(&self.path, e))?
        else {
            return Ok(false);
        };
        if !ready {
            // Миграция кеша v3 по одному модулю без повторного чтения BSL.
            let data: String = db
                .query_row("SELECT data FROM parts WHERE id=?", [id], |r| r.get(0))
                .map_err(|e| err(&self.path, e))?;
            let Ok(graph) = serde_json::from_str(&data) else {
                return Ok(false);
            };
            self.index_declarations(&db, id, scope, &graph)?;
        }
        db.prepare_cached("INSERT INTO seen VALUES(?,?)")
            .map_err(|e| err(&self.path, e))?
            .execute(params![id, stamp])
            .map_err(|e| err(&self.path, e))?;
        Ok(true)
    }

    pub fn definitions(&self, a: &Value, scope: &str) -> Result<Value> {
        let db = self.db()?;
        let query = a["query"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let mut stmt = db
            .prepare_cached(
                "SELECT p.path,d.spelling,d.line FROM declarations d
             JOIN graph_modules m ON m.id=d.part JOIN parts p ON p.id=d.part
             WHERE d.name=? AND m.scope=? ORDER BY p.path,d.line,d.rowid",
            )
            .map_err(|e| err(&self.path, e))?;
        let rows = stmt
            .query_map(params![query, scope], |r| {
                let path: String = r.get(0)?;
                let method: String = r.get(1)?;
                let line: i64 = r.get(2)?;
                Ok(json!({"path":path,"method":method,"line":line}))
            })
            .map_err(|e| err(&self.path, e))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| err(&self.path, e))?;
        let mut page = insights::page(rows, a);
        page["read_errors"] = json!(
            self.module_errors
                .iter()
                .filter(|(_, key)| key == scope)
                .count()
        );
        Ok(page)
    }

    pub fn graph(&self) -> Result<analysis::Graph> {
        let db = self.db()?;
        let mut graph = analysis::Graph::default();
        // Идём по индексу путей в том же порядке, что и при разборе в памяти.
        let mut stmt = db
            .prepare("SELECT p.data FROM parts p JOIN graph_modules m ON m.id=p.id ORDER BY p.path")
            .map_err(|e| err(&self.path, e))?;
        let mut rows = stmt.query([]).map_err(|e| err(&self.path, e))?;
        while let Some(row) = rows.next().map_err(|e| err(&self.path, e))? {
            let data = row
                .get_ref(0)
                .map_err(|e| err(&self.path, e))?
                .as_bytes()
                .map_err(|_| "Нет графа модуля")?;
            graph.merge(
                serde_json::from_slice(data)
                    .map_err(|_| "Повреждён граф SQLite. Обновите индекс")?,
            );
        }
        for (path, scope) in &self.module_errors {
            graph.add(path, scope, Err(String::new()));
        }
        Ok(graph)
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
    // Закрепляем снимок WAL для отложенного чтения, пока другой процесс может обновлять индекс.
    pub fn finish(&self) -> Result<()> {
        self.db()?.execute_batch("DELETE FROM code WHERE rowid IN (SELECT id FROM parts WHERE id NOT IN (SELECT id FROM seen));
        DELETE FROM parts WHERE id NOT IN (SELECT id FROM seen);
        INSERT INTO stamps SELECT id,stamp FROM seen WHERE true
        ON CONFLICT(id) DO UPDATE SET stamp=excluded.stamp
        WHERE stamps.stamp IS NOT excluded.stamp;
        DROP TABLE seen; COMMIT;
        BEGIN; SELECT id FROM graph_modules LIMIT 1;").map_err(|e|err(&self.path,e))
    }
    pub fn search(&self, a: &Value, allowed: impl Fn(&str) -> bool) -> Result<Value> {
        let q = a["query"].as_str().unwrap_or("").trim();
        if q.is_empty() || q.len() > 1024 {
            return Err("Укажите поисковую фразу до 1024 байт".into());
        }
        let phrase = format!("\"{}\"", q.replace('"', "\"\""));
        let db = self.db()?;
        let mut stmt=db.prepare("SELECT path,snippet(code,0,'[',']','…',24) FROM code JOIN parts ON parts.id=code.rowid WHERE code MATCH ? ORDER BY rank, path").map_err(|e|err(&self.path,e))?;
        let mut rows = stmt.query([phrase]).map_err(|e| err(&self.path, e))?;
        let mut out = vec![];
        let mut skip = a["offset"].as_u64().unwrap_or(0);
        while let Some(row) = rows.next().map_err(|e| err(&self.path, e))? {
            let path: String = row.get(0).map_err(|e| err(&self.path, e))?;
            if !allowed(&path) || !search::selected(&path, a) {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            out.push(json!({"path":path,"snippet":row.get::<_,String>(1).map_err(|e|err(&self.path,e))?}));
            if out.len() > a["limit"].as_u64().unwrap_or(50) as usize {
                break;
            }
        }
        Ok(json!(out))
    }
}
