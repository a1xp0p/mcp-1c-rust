//! Чтение доступных текстов из ответа GET /extensions. CFE не устанавливается, не выполняется и не пишется на диск.
use crate::*;
use base64::prelude::*;
use sha2::{Digest, Sha256};
use std::io::Read;
const MAX: usize = 16 * 1024 * 1024;
const END: usize = 0x7fffffff;
fn hex(b: &[u8]) -> Option<usize> {
    usize::from_str_radix(std::str::from_utf8(b).ok()?, 16).ok()
}
fn number(b: &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(b.try_into().ok()?) as usize)
}
// Цепочка страниц может быть разорвана. Ограничиваем число переходов и полный объём каждого чтения.
fn block(buf: &[u8], mut p: usize, budget: &mut usize) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut left = 0;
    for i in 0..4096 {
        let h = buf.get(p..p.checked_add(31)?)?;
        if i == 0 {
            left = hex(&h[2..10])?;
            if left > MAX {
                return None;
            }
            *budget = budget.checked_sub(left)?;
        }
        let len = hex(&h[11..19])?.min(left);
        out.extend_from_slice(buf.get(p + 31..p + 31 + len)?);
        left -= len;
        if left == 0 {
            return Some(out);
        }
        p = hex(&h[20..28])?;
        if p == END {
            return None;
        }
    }
    None
}
fn directory(buf: &[u8], budget: &mut usize) -> Option<Vec<(String, usize)>> {
    if !buf.starts_with(&[255, 255, 255, 127]) {
        return None;
    }
    let entries = block(buf, 16, budget)?;
    if entries.len() % 12 != 0 || entries.len() > 12 * 100000 {
        return None;
    }
    let mut files = vec![];
    for row in entries.as_chunks::<12>().0 {
        let head = block(buf, number(&row[..4])?, budget)?;
        let name = String::from_utf16(
            &head
                .get(20..)?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()?;
        files.push((name.trim_end_matches('\0').to_owned(), number(&row[4..8])?))
    }
    Some(files)
}
fn module(buf: &[u8], budget: &mut usize) -> Option<String> {
    if let Some(entries) = directory(buf, budget) {
        let (_, p) = entries.iter().find(|(k, _)| k == "text")?;
        return String::from_utf8(block(buf, *p, budget)?).ok();
    }
    // В управляемой форме исходник хранится строкой с удвоенными кавычками.
    let text = std::str::from_utf8(buf)
        .ok()?
        .trim_start_matches('\u{feff}');
    if !text.starts_with('{') {
        return None;
    }
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut field = String::new();
        while let Some(ch) = chars.next() {
            if ch == '"' {
                if chars.peek() != Some(&'"') {
                    break;
                }
                chars.next();
            }
            field.push(ch);
        }
        if field.lines().any(|line| {
            let s = line.trim().to_lowercase();
            ["процедура ", "функция ", "procedure ", "function "]
                .iter()
                .any(|prefix| s.starts_with(prefix))
        }) {
            return Some(field);
        }
    }
    None
}
pub fn inspect(v: &Value, args: &Value) -> Result<Value> {
    let mut results = vec![];
    let mut budget = 128 * 1024 * 1024;
    for ext in v.as_array().ok_or("Сервис не вернул список расширений")?
    {
        let name = ext["name"].as_str().ok_or("Нет имени расширения")?;
        if args["extension"].as_str().is_some_and(|e| e != name) {
            continue;
        }
        let data = ext["data"]
            .as_str()
            .ok_or("Нет данных CFE")?
            .replace(['\r', '\n', ' '], "");
        let bytes = BASE64_STANDARD
            .decode(data)
            .map_err(|_| "Неверный формат CFE")?;
        let mut modules = vec![];
        let mut skipped = 0;
        let directory = directory(&bytes, &mut budget);
        let supported = directory.is_some();
        for (key, p) in directory.unwrap_or_default() {
            let Some((id, suffix)) = key.rsplit_once('.') else {
                continue;
            };
            if uuid::Uuid::parse_str(id).is_err() || suffix.parse::<u32>().is_err() {
                continue;
            }
            let Some(data) = block(&bytes, p, &mut budget) else {
                skipped += 1;
                continue;
            };
            let mut raw = vec![];
            if flate2::read::DeflateDecoder::new(&data[..])
                .take((MAX + 1) as u64)
                .read_to_end(&mut raw)
                .is_err()
                || raw.len() > MAX
            {
                skipped += 1;
                continue;
            }
            budget = budget
                .checked_sub(raw.len())
                .ok_or("Превышен лимит чтения расширений")?;
            let Some(text) = module(&raw, &mut budget) else {
                continue;
            };
            let text = text.trim_start_matches('\u{feff}');
            if text.trim().is_empty() {
                continue;
            }
            let full = format!("{name}.{key}");
            let total = text.lines().count();
            if let Some(want) = args["extension_module"].as_str() {
                if want == full {
                    let start = args["offset"].as_u64().unwrap_or(0) as usize;
                    let limit = args["limit"].as_u64().unwrap_or(200) as usize;
                    return Ok(
                        json!({"source":"live","extension":name,"extension_module":full,"offset":start,"total":total,"text":text.lines().skip(start).take(limit).collect::<Vec<_>>().join("\n")}),
                    );
                }
            } else {
                let mut info = json!({"extension_module":full,"lines":total});
                if let Some(q) = args["query"].as_str() {
                    let q = q.to_lowercase();
                    let hits: Vec<_> = text
                        .lines()
                        .enumerate()
                        .filter(|(_, l)| l.to_lowercase().contains(&q))
                        .take(100)
                        .map(|(i, _)| i + 1)
                        .collect();
                    if hits.is_empty() {
                        continue;
                    }
                    info["lines_found"] = json!(hits);
                }
                modules.push(info)
            }
        }
        let hash = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        results.push(json!({"name":name,"modules":modules,"sha256":hash,"supported":supported,"skipped":skipped}))
    }
    if args.get("extension_module").is_some() {
        return Err("Нет доступного модуля с таким идентификатором".into());
    }
    Ok(
        json!({"source":"live","read_utc":time::OffsetDateTime::now_utc().unix_timestamp(),"extensions":results}),
    )
}
