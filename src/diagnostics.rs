//! Локальная диагностика. В журнал не передаются параметры подключения и заголовки.
//! Все копии одного журнала разделяют блокировку, в том числе при очистке и ротации.
use super::*;
use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

const FILES: usize = 4;
const MAX: u64 = 2 * 1024 * 1024;
const BODY: usize = 64 * 1024;
const PREFIX: &str = "{\"app\":\"mcp-1c-rust\",";
const FAILURE: &str = "Не удалось открыть журнал MCP. Проверьте права, место и формат файла";

#[derive(Clone, Default)]
pub struct Journal(Arc<Mutex<State>>);
#[derive(Default)]
struct State {
    path: Option<PathBuf>,
    enabled: bool,
    bodies: bool,
    verbose: bool,
    quiet: bool,
    generation: u64,
    error: bool,
}
#[derive(Default)]
pub struct Filter {
    pub base: String,
    pub tool: String,
    pub level: String,
    pub search: String,
}

fn file(path: &Path, i: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    if i != 0 {
        name.push(format!(".{i}"))
    }
    name.into()
}
// Не присоединяемся к произвольному файлу и не удаляем чужие .1, .2, .3.
fn size(p: &Path) -> Result<u64> {
    let meta = match fs::symlink_metadata(p) {
        Ok(m) if m.is_file() => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        _ => return Err(FAILURE.into()),
    };
    if meta.len() > MAX {
        return Err(FAILURE.into());
    }
    if meta.len() > 0 {
        use std::io::Read;
        let mut start = [0; PREFIX.len()];
        fs::File::open(p)
            .and_then(|mut f| f.read_exact(&mut start))
            .map_err(|_| FAILURE)?;
        if start != PREFIX.as_bytes() {
            return Err(FAILURE.into());
        }
    }
    Ok(meta.len())
}
fn writer(path: &Path, new: bool) -> Result<fs::File> {
    let mut o = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.create(true)
        .create_new(new)
        .append(true)
        .open(path)
        .map_err(|_| FAILURE.into())
}
fn append(path: &Path, line: &str) -> Result<()> {
    let len = size(path)?;
    if len + line.len() as u64 > MAX {
        for i in 1..FILES {
            let previous = file(path, i);
            if size(&previous)? == 0 && previous.exists() {
                return Err(FAILURE.into());
            }
        }
        let last = file(path, FILES - 1);
        if last.exists() {
            fs::remove_file(last).map_err(|_| FAILURE)?;
        }
        for i in (1..FILES).rev() {
            let old = file(path, i - 1);
            if old.exists() {
                fs::rename(old, file(path, i)).map_err(|_| FAILURE)?;
            }
        }
    }
    writer(path, false)?
        .write_all(line.as_bytes())
        .map_err(|_| FAILURE.into())
}
fn sensitive(k: &str) -> bool {
    let key = k.to_lowercase().replace(['-', '_', ' '], "");
    [
        "password",
        "passwd",
        "парол",
        "secret",
        "секрет",
        "token",
        "токен",
        "authorization",
        "apikey",
        "ключдоступа",
        "ключapi",
        "cookie",
        "credential",
        "privatekey",
        "accesskey",
        "signingkey",
        "ключдоступаapi",
        "ключавторизации",
        "ключсервиса",
        "sessionid",
        "headers",
        "заголовки",
    ]
    .iter()
    .any(|s| key.contains(s))
        || matches!(key.as_str(), "pwd" | "key" | "auth" | "ключ")
}
fn clean(s: &str, pass: &str) -> String {
    static HIDDEN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"(?i)(bearer\s+|basic\s+|://[^\s/]*@|(?:парол\w*|password|passwd|pwd|secret|секрет|authorization|ключ|key|token|токен|cookie|auth)["'\s]*[:=]|gh[pousr]_|github_pat_|sk-[A-Za-z0-9_-]{12}|BEGIN .*PRIVATE KEY)"#).unwrap()
    });
    if (!pass.is_empty() && s.contains(pass)) || HIDDEN.is_match(s) {
        "[скрыто]".into()
    } else {
        s.chars().take(512).collect()
    }
}
// Учитываем и табличный формат, где имена секретных полей отделены от значений.
fn redact(v: &mut Value, pass: &str) {
    match v {
        Value::Object(m) => {
            let hidden = m
                .get("columns")
                .and_then(Value::as_array)
                .is_some_and(|cols| {
                    cols.iter().any(|c| {
                        sensitive(c.as_str().unwrap_or(""))
                            || c.get("name").and_then(Value::as_str).is_some_and(sensitive)
                            || sensitive(&c.to_string())
                    })
                });
            let named = ["name", "key", "field", "Имя", "Ключ"]
                .iter()
                .any(|k| m.get(*k).and_then(Value::as_str).is_some_and(sensitive));
            for (k, mut item) in std::mem::take(m) {
                if sensitive(&k) || named || hidden && matches!(k.as_str(), "rows" | "data") {
                    item = json!("[скрыто]")
                } else {
                    redact(&mut item, pass)
                }
                m.insert(clean(&k, pass), item);
            }
        }
        Value::Array(a) => {
            for item in a {
                redact(item, pass)
            }
        }
        Value::String(s) => {
            let filtered = clean(s, pass);
            if filtered == "[скрыто]" {
                *s = filtered
            }
        }
        _ => {}
    }
}
// Ограничиваем объём ещё до клонирования ответа. Большие данные не режем посреди JSON.
struct Counter(usize);
impl Write for Counter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 += buf.len();
        if self.0 > BODY {
            return Err(std::io::Error::other("limit"));
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn body(v: &Value, pass: &str) -> Value {
    if serde_json::to_writer(Counter(0), v).is_err() {
        return json!({"omitted":"Больше 64 КиБ"});
    }
    let mut copy = v.clone();
    redact(&mut copy, pass);
    if serde_json::to_writer(Counter(0), &copy).is_err() {
        return json!({"omitted":"Больше 64 КиБ"});
    }
    copy
}
impl Journal {
    pub fn new(path: PathBuf) -> Self {
        Self(Arc::new(Mutex::new(State {
            path: Some(path),
            ..Default::default()
        })))
    }
    pub fn configure(&self, enabled: bool, bodies: bool, verbose: bool, quiet: bool) -> Result<()> {
        let mut s = self.0.lock().map_err(|_| FAILURE)?;
        if enabled {
            let p = s.path.as_ref().ok_or(FAILURE)?;
            if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).map_err(|_| FAILURE)?
            }
            for i in 0..FILES {
                size(&file(p, i))?;
            }
            writer(p, false)?;
        }
        s.enabled = enabled;
        s.bodies = enabled && bodies;
        s.verbose = verbose && !quiet;
        s.quiet = quiet;
        s.generation += 1;
        s.error = false;
        Ok(())
    }
    // Ошибки подготовки к вызову возникают до создания Server. Не принимаем здесь
    // пользовательские JSON или содержимое исключений транспортных библиотек.
    pub fn failed(&self, base: &str, tool: &str, message: &str) {
        Trace::begin(self, base, tool, &Value::Null, "").finish(&Err(message.to_owned()))
    }
    // Служебные вызовы протокола не содержат тела переписки с моделью.
    pub fn protocol(&self, method: &str, success: bool) {
        let t = Trace::begin(self, "stdio", method, &Value::Null, "");
        if success {
            t.finish(&Ok(Value::Null))
        } else {
            t.finish(&Err("Ошибка JSON-RPC".into()))
        }
    }
    pub fn status(&self) -> Value {
        let s = self.0.lock().unwrap();
        json!({"enabled":s.enabled,"bodies":s.bodies,"error":s.error,"files":FILES,"mib":MAX/1048576})
    }
    pub fn clear(&self) -> Result<()> {
        let mut s = self.0.lock().map_err(|_| FAILURE)?;
        s.generation += 1;
        let p = s.path.as_ref().ok_or(FAILURE)?;
        for i in 0..FILES {
            let path = file(p, i);
            if size(&path)? > 0 {
                fs::remove_file(path).map_err(|_| FAILURE)?
            }
        }
        s.error = false;
        Ok(())
    }
    // Просмотр и экспорт используют один фильтр и один порядок, от новых к старым.
    fn rows(&self, f: &Filter, offset: usize, limit: usize) -> Result<Value> {
        let s = self.0.lock().map_err(|_| FAILURE)?;
        let p = s.path.as_ref().ok_or(FAILURE)?;
        let mut rows = vec![];
        let mut total = 0usize;
        let mut bases = std::collections::BTreeSet::new();
        let mut tools = std::collections::BTreeSet::new();
        let search = f.search.to_lowercase();
        for i in 0..FILES {
            let path = file(p, i);
            if size(&path)? == 0 {
                continue;
            }
            let lines = BufReader::new(fs::File::open(path).map_err(|_| FAILURE)?)
                .lines()
                .collect::<std::io::Result<Vec<_>>>()
                .map_err(|_| FAILURE)?;
            for line in lines.into_iter().rev() {
                let Ok(row) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if row["app"] != "mcp-1c-rust" {
                    continue;
                }
                if let Some(b) = row["base"].as_str() {
                    bases.insert(b.to_owned());
                }
                if let Some(t) = row["tool"].as_str() {
                    tools.insert(t.to_owned());
                }
                if !f.base.is_empty() && row["base"] != f.base
                    || !f.tool.is_empty() && row["tool"] != f.tool
                    || !f.level.is_empty() && row["level"] != f.level
                    || !search.is_empty() && !line.to_lowercase().contains(&search)
                {
                    continue;
                }
                if total >= offset && rows.len() < limit {
                    rows.push(row)
                }
                total += 1;
            }
        }
        Ok(json!({"rows":rows,"total":total,"bases":bases,"tools":tools}))
    }
    pub fn page(&self, f: &Filter, offset: usize) -> Result<Value> {
        self.rows(f, offset, 25)
    }
    pub fn export(&self, f: &Filter, path: &Path) -> Result<usize> {
        let data = self.rows(f, 0, usize::MAX)?;
        let mut out = writer(path, true)?;
        serde_json::to_writer_pretty(&mut out, &data["rows"])
            .and_then(|_| out.flush().map_err(serde_json::Error::io))
            .map_err(|_| "Ошибка записи экспорта MCP")?;
        Ok(data["total"].as_u64().unwrap() as usize)
    }
}

// Смена режима сбрасывает поколение. Завершившийся позже запрос не восстановит
// очищенные записи и не попадёт в журнал после выключения диагностики.
pub(crate) struct Trace<'a> {
    journal: &'a Journal,
    generation: u64,
    start: Instant,
    bodies: bool,
    pass: &'a str,
    record: Value,
}
impl<'a> Trace<'a> {
    pub fn begin(
        journal: &'a Journal,
        base: &str,
        tool: &str,
        args: &Value,
        pass: &'a str,
    ) -> Self {
        let s = journal.0.lock().unwrap();
        let active = s.enabled || s.verbose;
        let mut t = Self {
            journal,
            generation: s.generation,
            start: Instant::now(),
            // Тексты заметок и исходников не должны попадать даже в подробный журнал.
            bodies: s.bodies
                && !tool.starts_with("memory_")
                && !tool.starts_with("external_")
                && !crate::is_mutation(tool)
                && !crate::jobs::execution(tool)
                && !crate::development::TOOLS
                    .iter()
                    .any(|entry| entry.0 == tool)
                && !matches!(
                    tool,
                    "read_record" | "compare_records" | "service_info" | "extension_inventory"
                )
                && !matches!(tool, "query_package" | "check_bsl" | "live_extensions"),
            pass,
            record: Value::Null,
        };
        drop(s);
        if active {
            t.record = json!({"app":"mcp-1c-rust","id":uuid::Uuid::new_v4().to_string(),"tool":clean(tool,pass),"base":clean(base,pass),"source":"MCP"});
            t.emit("DEBUG", "start");
            t.payload("request", args);
        }
        t
    }
    pub fn source(&mut self, source: &str) {
        if !self.record.is_null() {
            self.record["source"] = json!(source)
        }
    }
    pub fn route(&mut self, post: bool, path: &str) {
        if !self.record.is_null() {
            self.record["method"] = json!(if post { "POST" } else { "GET" });
            self.record["route"] = json!(clean(path, self.pass))
        }
    }
    pub fn status(&mut self, status: u16) {
        if !self.record.is_null() {
            self.record["status"] = json!(status)
        }
    }
    pub fn size(&mut self, bytes: usize) {
        if !self.record.is_null() {
            self.record["bytes"] = json!(bytes)
        }
    }
    pub fn payload(&mut self, key: &str, v: &Value) {
        if self.bodies {
            self.record[key] = body(v, self.pass)
        }
    }
    pub fn finish(mut self, result: &Result<Value>) {
        if self.record.is_null() {
            return;
        }
        match result {
            Ok(v) => {
                self.payload("response", v);
                self.emit("INFO", "finish")
            }
            Err(e) => {
                self.record["error"] = json!(clean(e, self.pass));
                self.emit("ERROR", "finish")
            }
        }
    }
    fn emit(&mut self, level: &str, event: &str) {
        let mut s = self.journal.0.lock().unwrap();
        if s.generation != self.generation {
            return;
        }
        let r = &mut self.record;
        r["level"] = json!(level);
        r["event"] = json!(event);
        r["time"] = json!(
            time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        );
        r["ms"] = json!(self.start.elapsed().as_millis() as u64);
        if s.verbose {
            let mut brief = r.clone();
            for key in ["request", "response", "http_request", "http_response"] {
                brief.as_object_mut().unwrap().remove(key);
            }
            let _ = writeln!(std::io::stderr(), "{brief}");
        }
        if s.enabled && append(s.path.as_ref().unwrap(), &format!("{r}\n")).is_err() {
            if !s.quiet && !s.error {
                let _ = writeln!(std::io::stderr(), "{FAILURE}");
            }
            s.error = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_mode_discards_in_flight_data() {
        let path = std::env::temp_dir().join(format!("mcp-{}.log", uuid::Uuid::new_v4()));
        let log = Journal::new(path.clone());
        log.configure(true, true, false, false).unwrap();
        let t = Trace::begin(&log, "Test", "run", &json!({"query":"demo"}), "");
        log.clear().unwrap();
        t.finish(&Ok(json!({"old":1})));
        assert!(!path.exists());
        let t = Trace::begin(
            &log,
            "Test",
            "run",
            &json!({"text":"test-value"}),
            "test-value",
        );
        log.configure(false, false, false, false).unwrap();
        t.finish(&Ok(json!({"old":1})));
        let rows = log.page(&Filter::default(), 0).unwrap();
        assert_eq!(rows["total"], 1);
        assert_eq!(rows["rows"][0]["event"], "start");
        log.clear().unwrap();
        assert_eq!(
            body(&json!({"comment":"some test-value"}), "test-value")["comment"],
            "[скрыто]"
        );
    }
}
