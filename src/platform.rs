//! Локальная справка платформы. HTML читается в памяти без исполнения скриптов и переходов по ссылкам.
use crate::*;
use regex::Regex;
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    path::PathBuf,
    sync::{LazyLock, OnceLock},
};
pub struct Book {
    version: String,
    pages: Vec<(String, String)>,
    aliases: BTreeMap<String, usize>,
}
static BOOK: OnceLock<Result<Book>> = OnceLock::new();
pub fn book() -> Result<&'static Book> {
    BOOK.get_or_init(load).as_ref().map_err(Clone::clone)
}
fn source() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("MCP_1C_HBK") {
        return Ok(p.into());
    }
    let dir = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join("1cv8");
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("bin/shcntx_ru.hbk"))
        .filter(|p| p.is_file())
        .max_by_key(|p| {
            version(p)
                .split('.')
                .filter_map(|s| s.parse::<u32>().ok())
                .collect::<Vec<_>>()
        })
        .ok_or("Укажите путь к shcntx_ru.hbk в MCP_1C_HBK".into())
}
fn version(p: &std::path::Path) -> String {
    p.ancestors()
        .nth(2)
        .and_then(|d| d.file_name())
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}
// В HBK несколько вложенных ZIP. Конец каталога определяет границы архива независимо от версии платформы.
fn load() -> Result<Book> {
    let path = source()?;
    let mut buf = vec![];
    std::fs::File::open(&path)
        .map_err(|_| "Нет файла HBK")?
        .take(256 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|_| "Ошибка чтения HBK")?;
    let mut result = Book {
        version: version(&path),
        pages: vec![],
        aliases: BTreeMap::new(),
    };
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>|\s+").unwrap());
    for (i, b) in buf.windows(22).enumerate() {
        if !b.starts_with(b"PK\x05\x06") {
            continue;
        }
        let size = |n: usize| u32::from_le_bytes(b[n..n + 4].try_into().unwrap()) as usize;
        let Some(start) = i.checked_sub(size(12) + size(16)) else {
            continue;
        };
        let Some(bytes) = buf.get(start..i + 22 + u16::from_le_bytes([b[20], b[21]]) as usize)
        else {
            continue;
        };
        let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else {
            continue;
        };
        if zip.len() < 10 {
            continue;
        }
        let mut total = 0;
        for j in 0..zip.len() {
            let Ok(entry) = zip.by_index(j) else { continue };
            if !entry.name().is_ok_and(|n| n.ends_with(".html")) || entry.size() > 2_000_000 {
                continue;
            }
            let mut html = String::new();
            if entry.take(2_000_000).read_to_string(&mut html).is_err() {
                continue;
            }
            total += html.len();
            if total > 600_000_000 {
                return Err("Слишком большой объём HTML".into());
            }
            let Some((title, _)) = html.split_once("</h1>") else {
                continue;
            };
            let title = title.rsplit('>').next().unwrap_or("").trim();
            let text = TAG
                .replace_all(&html, " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&nbsp;", " ")
                .replace("&quot;", "\"")
                .replace("&amp;", "&");
            let (ru, en) = title.split_once(" (").unwrap_or((title, ""));
            for name in [ru, en.trim_end_matches(')')] {
                if !name.is_empty() {
                    let k = name.to_lowercase();
                    let short = k
                        .strip_prefix("глобальный контекст.")
                        .or_else(|| k.strip_prefix("global context."))
                        .unwrap_or(&k);
                    result
                        .aliases
                        .entry(short.into())
                        .or_insert(result.pages.len());
                }
            }
            result.pages.push((title.to_owned(), text));
        }
        if !result.pages.is_empty() {
            return Ok(result);
        }
    }
    Err("Не обнаружены страницы справки HBK".into())
}
impl Book {
    pub fn exact(&self, k: &str) -> Option<&str> {
        self.aliases.get(k).map(|i| self.pages[*i].1.as_str())
    }
    pub fn lookup(&self, a: &Value) -> Value {
        let q = a["query"].as_str().unwrap().trim().to_lowercase();
        let limit = a["limit"].as_u64().unwrap_or(5).min(30) as usize;
        let offset = a["offset"].as_u64().unwrap_or(0) as usize;
        let exact = self.aliases.get(&q).copied();
        let rows:Vec<_>=exact.into_iter().chain(self.pages.iter().enumerate().filter(|(i,(t,_))|Some(*i)!=exact&&t.to_lowercase().contains(&q)).map(|(i,_)|i)).skip(offset).take(limit).map(|i|json!({"title":self.pages[i].0,"text":self.pages[i].1.chars().take(8000).collect::<String>()})).collect();
        json!({"version":self.version,"pages":self.pages.len(),"rows":rows})
    }
}
