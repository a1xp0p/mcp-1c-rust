//! Лексическая проверка пакета выполняется до HTTP. Проверка метаданных полностью локальна.
use crate::{
    analysis::{Token, tokens, w},
    *,
};
use std::collections::{BTreeMap, BTreeSet};
fn identifier(k: &str) -> bool {
    k.starts_with(|c: char| c == '_' || c.is_alphabetic())
        && k.chars().all(|c| c == '_' || c.is_alphanumeric())
}
fn split(text: &str) -> Result<Vec<Vec<Token>>> {
    let mut parts = vec![];
    let mut part = vec![];
    let mut depth = 0;
    for t in tokens(text) {
        match t.word.as_str() {
            ";" if depth == 0 => {
                if !part.is_empty() {
                    parts.push(std::mem::take(&mut part))
                }
                continue;
            }
            "(" => depth += 1,
            ")" => depth -= 1,
            "\"" | "'" | ";" => return Err("Проверьте кавычки и разделители".into()),
            _ => {}
        }
        if depth < 0 {
            return Err("Лишняя закрывающая скобка".into());
        }
        part.push(t);
    }
    if !part.is_empty() {
        parts.push(part)
    }
    if depth != 0 || !(1..=64).contains(&parts.len()) {
        return Err("Проверьте скобки и число запросов (1–64)".into());
    }
    for t in &parts {
        if t.len() < 2
            || !matches!(w(t, 0), "выбрать" | "select")
            || t.iter().any(|x| {
                matches!(
                    x.word.as_str(),
                    "delete"
                        | "update"
                        | "drop"
                        | "insert"
                        | "уничтожить"
                        | "удалить"
                        | "изменить"
                        | "вставить"
                )
            })
        {
            return Err("В пакете допускается только ВЫБРАТЬ".into());
        }
    }
    Ok(parts)
}
fn into(t: &[Token]) -> Option<usize> {
    t.iter()
        .position(|x| matches!(x.word.as_str(), "поместить" | "into"))
}
pub fn prepare(a: &mut Value) -> Result<()> {
    let raw = a["query"].as_str().unwrap();
    let parts = split(raw)?;
    let mut tables = vec![];
    let mut statements = vec![];
    for (n, t) in parts.iter().enumerate() {
        if into(t).is_none() {
            tables.push(n)
        }
        let last = t.last().unwrap();
        let end = last.end;
        statements.push(raw[t[0].pos..end].to_owned());
    }
    let mut seen = BTreeSet::new();
    let selected = if let Some(indices) = a["result_indices"].as_array() {
        indices
            .iter()
            .map(|v| {
                v.as_u64()
                    .map(|n| n as usize)
                    .filter(|n| *n < tables.len() && seen.insert(*n))
                    .ok_or("Недопустимый или повторный индекс результата")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?
    } else {
        tables.len().checked_sub(1).into_iter().collect()
    };
    if let Some(params) = a["parameters"].as_object() {
        for (name, p) in params {
            let v = &p["value"];
            let valid = match p["type"].as_str().unwrap_or_default() {
                "number" => v.as_str().is_some_and(|s| {
                    s.len() <= 40
                        && s.parse::<serde_json::Number>().is_ok()
                        && !s.contains(['e', 'E'])
                }),
                "date" => v.as_str().is_some_and(query::valid_date),
                "string" => v.is_string(),
                "boolean" => v.is_boolean(),
                "null" => v.is_null(),
                "reference" => {
                    v["type"].as_str().is_some_and(|s| {
                        s.split_once('.').is_some_and(|(k, n)| {
                            matches!(k, "Catalog" | "Document") && identifier(n)
                        })
                    }) && v["uuid"]
                        .as_str()
                        .is_some_and(|u| uuid::Uuid::parse_str(u).is_ok())
                }
                "enum" => {
                    v["type"]
                        .as_str()
                        .and_then(|s| s.strip_prefix("Enum."))
                        .is_some_and(identifier)
                        && v["member"].as_str().is_some_and(identifier)
                }
                _ => false,
            };
            if !identifier(name) || !valid {
                return Err("Неверное имя, тип или значение параметра пакета".into());
            }
        }
    }
    let timeout = a["timeout"].as_u64().unwrap_or(30);
    if timeout > 120 {
        return Err("Таймаут пакета не более 120 секунд".into());
    }
    let limit = a["row_limit"].as_u64().unwrap_or(100);
    let params = a.get("parameters").cloned().unwrap_or(json!({}));
    *a = json!({"statements":statements,"parameters":params,"timeout":timeout,"row_limit":limit,"result_indices":selected,"tables":tables});
    Ok(())
}
pub fn response(v: Value, a: &Value) -> Result<Value> {
    let rows = v["results"]
        .as_array()
        .ok_or("Сервис не подтвердил выполнение пакета")?;
    let ids = a["result_indices"].as_array().unwrap();
    let mut total = 0;
    if rows.len() != ids.len() {
        return Err("Не все результаты пакета получены".into());
    }
    for (r, id) in rows.iter().zip(ids) {
        let count = r["rows"].as_array().ok_or("Нет строк результата")?.len();
        total += count;
        if r["index"] != *id || count > a["row_limit"].as_u64().unwrap() as usize || total > 2000 {
            return Err("Неверный индекс или превышен лимит пакета".into());
        }
    }
    Ok(v)
}
type Fields = BTreeSet<String>;
fn names(v: &Value, virtual_name: &str) -> Fields {
    let standard = match v["kind"].as_str().unwrap_or_default() {
        "Catalog" => {
            "ссылка код наименование пометкаудаления родитель владелец этогруппа предопределенный ref code description deletionmark parent owner"
        }
        "Document" => {
            "ссылка пометкаудаления дата номер проведен ref date number posted deletionmark"
        }
        kind if kind.ends_with("Register") => {
            "период регистратор номерстроки активность виддвижения recorder period linenumber active recordtype"
        }
        _ => "ссылка код наименование ref code description",
    };
    let mut names: Fields = standard.split_whitespace().map(str::to_string).collect();
    for f in v["fields"].as_array().unwrap() {
        let name = f["name"].as_str().unwrap_or_default().to_lowercase();
        names.insert(name.clone());
        if f["kind"] == "Resource" && !virtual_name.is_empty() {
            for suffix in [
                "остаток",
                "приход",
                "расход",
                "оборот",
                "начальныйостаток",
                "конечныйостаток",
                "balance",
                "turnover",
            ] {
                names.insert(format!("{name}{suffix}"));
            }
        }
    }
    names
}
fn after(t: &[Token], mut i: usize) -> usize {
    if w(t, i) == "(" {
        let mut depth = 0;
        while i < t.len() {
            match w(t, i) {
                "(" => depth += 1,
                ")" => depth -= 1,
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
    }
    if matches!(w(t, i), "как" | "as") {
        i += 1
    }
    i
}
pub fn validate(a: &Value, resolve: impl Fn(&str) -> Option<Value>) -> Result<Value> {
    let parts = split(a["query"].as_str().unwrap())?;
    let mut temp = BTreeMap::<String, Fields>::new();
    let mut diagnostics = vec![];
    for (n, t) in parts.iter().enumerate() {
        let mut aliases = BTreeMap::new();
        let mut sources = BTreeSet::new();
        for (i, x) in t.iter().enumerate() {
            if !matches!(x.word.as_str(), "из" | "from" | "соединение" | "join") {
                continue;
            }
            let first = w(t, i + 1);
            if first == "(" {
                continue;
            }
            let mut end = i + 2;
            let mut alias = first;
            let fields = if w(t, end) == "." {
                alias = w(t, end + 1);
                end += 2;
                let id = format!("{}.{}", metadata::kind(first), alias);
                let mut virt = "";
                if w(t, end) == "." {
                    virt = w(t, end + 1);
                    end += 2;
                }
                if let Some(obj) = resolve(&id) {
                    if !virt.is_empty()
                        && !matches!(
                            virt,
                            "остатки"
                                | "обороты"
                                | "остаткииобороты"
                                | "срезпоследних"
                                | "срезпервых"
                                | "balance"
                                | "turnovers"
                                | "balanceandturnovers"
                                | "slicelast"
                                | "slicefirst"
                                | "движенияссубконто"
                                | "фактическийпериоддействия"
                        )
                        && !obj["fields"].as_array().unwrap().iter().any(|f| {
                            f["kind"] == "TabularSection"
                                && f["name"].as_str().is_some_and(|s| s.to_lowercase() == virt)
                        })
                    {
                        diagnostics.push(json!({"query":n,"line":x.line,"unknown_virtual":virt}));
                    }
                    Some(names(&obj, virt))
                } else {
                    diagnostics.push(json!({"query":n,"line":x.line,"unknown_table":id}));
                    None
                }
            } else {
                let f = temp.get(first).cloned();
                if f.is_none() {
                    diagnostics.push(json!({"query":n,"line":x.line,"unknown_table":first}));
                }
                f
            };
            sources.extend(i + 1..end);
            let p = after(t, end);
            if identifier(w(t, p))
                && !matches!(
                    w(t, p),
                    "где"
                        | "where"
                        | "по"
                        | "on"
                        | "левое"
                        | "left"
                        | "внутреннее"
                        | "inner"
                        | "упорядочить"
                        | "сгруппировать"
                )
            {
                alias = w(t, p)
            }
            if let Some(fields) = fields {
                aliases.insert(alias, fields);
            }
        }
        for (i, x) in t.iter().enumerate() {
            if sources.contains(&i) || w(t, i + 1) != "." {
                continue;
            }
            let field = w(t, i + 2);
            if let Some(fields) = aliases.get(x.word.as_str())
                && field != "*"
                && !fields.contains("*")
                && !fields.contains(field)
            {
                diagnostics
                    .push(json!({"query":n,"line":x.line,"alias":x.word,"unknown_field":field}));
            }
        }
        // Без псевдонима проверяем простые поля выборки только при единственном источнике.
        if aliases.len() == 1
            && let Some(fields) = aliases.values().next()
            && !fields.contains("*")
        {
            for i in 1..t.len() {
                if matches!(w(t, i), "из" | "from" | "поместить" | "into") {
                    break;
                }
                if identifier(w(t, i))
                    && matches!(w(t, i - 1), "выбрать" | "select" | ",")
                    && matches!(
                        w(t, i + 1),
                        "из" | "from" | "как" | "as" | "поместить" | "into" | ","
                    )
                    && !matches!(w(t, i), "ложь" | "истина" | "false" | "true" | "null")
                    && !fields.contains(w(t, i))
                {
                    diagnostics.push(json!({"query":n,"line":t[i].line,"unknown_field":w(t,i)}));
                }
            }
        }
        if let Some(pos) = into(t) {
            let mut cols = Fields::new();
            for i in 1..pos {
                if matches!(w(t, i - 1), "как" | "as")
                    || matches!(w(t, i + 1), "," | "поместить" | "into")
                {
                    cols.insert(w(t, i).into());
                }
            }
            temp.insert(w(t, pos + 1).into(), cols);
        }
    }
    Ok(
        json!({"executed":false,"statements":parts.len(),"temporary":temp.keys().collect::<Vec<_>>(),"diagnostics":diagnostics,"analysis":"static"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_keeps_literals_and_indices() {
        let mut a = json!({"query":"// test\nВЫБРАТЬ \";\" КАК Символ; SELECT 1 INTO T; SELECT 2;","row_limit":1000,"parameters":{"n":{"type":"number","value":"-7.12"},"link":{"type":"reference","value":{"type":"Document.Test","uuid":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"}}}});
        prepare(&mut a).unwrap();
        assert_eq!(a["statements"][0], "ВЫБРАТЬ \";\" КАК Символ");
        assert_eq!(a["tables"], json!([0, 2]));
        assert_eq!(a["result_indices"], json!([1]));
        assert!(response(json!({"results":[{"index":0,"rows":[]}]}), &a).is_err());
        let mut empty = json!({"query":"SELECT 1","result_indices":[]});
        prepare(&mut empty).unwrap();
        assert_eq!(empty["result_indices"], json!([]));
    }
    #[test]
    fn bad_packages_fail_before_transport() {
        for q in [
            "SELECT",
            "SELECT (",
            "SELECT \"bad",
            "SELECT 1;DROP TABLE T",
            "SELECT 1; УНИЧТОЖИТЬ ВТ",
        ] {
            assert!(prepare(&mut json!({"query":q})).is_err())
        }
    }
}
