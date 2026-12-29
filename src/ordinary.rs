//! Контейнер 1С с 32-битными смещениями. Правка без пересборки страниц.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
const END: usize = 0x7fff_ffff;
const INVALID: &str = "Неподдерживаемый или повреждённый Form.bin";

fn ptr(s: &[u8]) -> usize {
    u32::from_le_bytes(s[..4].try_into().unwrap()) as usize
}

fn block(data: &[u8], pos: usize) -> Result<std::ops::Range<usize>> {
    let h = data.get(pos..pos + 31).ok_or(INVALID)?;
    if !h.starts_with(b"\r\n") || !h.ends_with(b" \r\n") || h[10] != 32 || h[19] != 32 {
        return Err(INVALID.into());
    }
    let hex = |n| {
        usize::from_str_radix(std::str::from_utf8(&h[n..n + 8]).unwrap_or(""), 16)
            .map_err(|_| INVALID)
    };
    let len = hex(2)?;
    let cap = hex(11)?;
    if len > cap || pos + 31 + cap > data.len() || hex(20)? != END {
        return Err("Поддерживаются только одиночные страницы Form.bin".into());
    }
    Ok(pos + 31..pos + 31 + len)
}

pub fn call(name: &str, a: &Value) -> Result<Value> {
    let mut bytes = STANDARD
        .decode(a["content"].as_str().unwrap_or(""))
        .map_err(|_| "Нужен base64")?;
    if bytes.len() < 47 || ptr(&bytes) != END {
        return Err(INVALID.into());
    }
    let toc = block(&bytes, 16)?;
    if toc.is_empty() || toc.len() % 12 != 0 || toc.len() > 12 * 128 {
        return Err(INVALID.into());
    }
    let mut rows = vec![];
    let mut ranges = Vec::new();
    ranges.push(0..toc.end);
    let mut form = None;
    for entry in bytes[toc].as_chunks::<12>().0 {
        let header = block(&bytes, ptr(entry))?;
        let body = block(&bytes, ptr(&entry[4..]))?;
        for r in [&header, &body] {
            if ranges
                .iter()
                .any(|b| r.start - 31 < b.end && r.end > b.start)
            {
                return Err(INVALID.into());
            }
            ranges.push(r.start - 31..r.end)
        }
        let raw = bytes[header].get(20..).ok_or(INVALID)?;
        let key = String::from_utf16(
            &raw.as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .take_while(|v| *v != 0)
                .collect::<Vec<_>>(),
        )
        .map_err(|_| INVALID)?;
        let text = std::str::from_utf8(&bytes[body.clone()]).ok();
        if key.eq_ignore_ascii_case("form") && form.replace(body.clone()).is_some() {
            return Err(INVALID.into());
        }
        rows.push(json!({"name":key,"bytes":body.len(),"preview":text.map(|s|s.chars().take(512).collect::<String>())}))
    }
    let body = form.ok_or("Нет записи form")?;
    let mut out = json!({"entries":rows,"format":"1C-32"});
    if name == "ordinary_form_edit" {
        let expected = a["expected"].as_str().ok_or(INVALID)?;
        let replacement = a["replacement"].as_str().ok_or(INVALID)?;
        if expected.len() != replacement.len()
            || [expected, replacement]
                .iter()
                .any(|s| s.contains(['"', '\r', '\n', '\0']))
        {
            return Err("Нужны простые строки одной длины UTF-8".into());
        }
        let text = std::str::from_utf8(&bytes[body.clone()]).map_err(|_| INVALID)?;
        let re = regex::Regex::new(r#""(?:""|[^"])*""#).unwrap();
        let hits: Vec<_> = re
            .find_iter(text)
            .filter(|m| &text[m.start() + 1..m.end() - 1] == expected)
            .take(2)
            .collect();
        let [hit] = hits.as_slice() else {
            return Err("Строка не найдена или неоднозначна".into());
        };
        let begin = body.start + hit.start() + 1;
        bytes[begin..begin + replacement.len()].copy_from_slice(replacement.as_bytes());
        out["content"] = json!(STANDARD.encode(bytes));
    }
    Ok(out)
}
