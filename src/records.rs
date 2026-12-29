//! Доступ к одной записи. Сервер не принимает произвольный BSL или текст запроса на запись.
use super::*;

pub fn is_mutation(name: &str) -> bool {
    matches!(name, "create_record" | "update_record" | "delete_record")
}

fn ident(s: &str) -> bool {
    s.chars().count() <= 100
        && s.starts_with(|c: char| c == '_' || c.is_alphabetic())
        && s.chars().all(|c| c == '_' || c.is_alphanumeric())
}
fn check_values(v: &Value) -> Result<()> {
    let m = v.as_object().ok_or("Нужен объект реквизитов")?;
    if m.len() > 100
        || m.iter().any(|(k, v)| {
            !ident(k)
                || v.is_array()
                || v.is_null()
                || (v.is_object()
                    && !matches!(
                        v["type"].as_str(),
                        Some("date" | "number" | "reference" | "enum")
                    ))
        })
    {
        return Err("Проверьте реквизиты. Допустимы строки, числа, булево и типизированные date, number, reference, enum".into());
    }
    Ok(())
}
pub fn validate(name: &str, a: &Value) -> Result<()> {
    if !matches!(a["object_type"].as_str(), Some("Catalog" | "Document"))
        || !a["object_name"].as_str().is_some_and(ident)
    {
        return Err("Нужен справочник или документ и его техническое имя".into());
    }
    for k in ["uuid", "other_uuid"] {
        if let Some(v) = a.get(k)
            && !v.as_str().is_some_and(|s| {
                uuid::Uuid::parse_str(s)
                    .is_ok_and(|id| !id.is_nil() && id.to_string().eq_ignore_ascii_case(s))
            })
        {
            return Err("Укажите непустой UUID записи".into());
        }
    }
    if let Some(fields) = a["fields"].as_array() {
        let mut keys = std::collections::BTreeSet::new();
        if fields.is_empty()
            || fields.len() > 100
            || !fields.iter().all(|v| {
                v.as_str()
                    .is_some_and(|s| ident(s) && keys.insert(s.to_lowercase()))
            })
        {
            return Err("Укажите до 100 различных имён полей".into());
        }
    }
    if !is_mutation(name) {
        return Ok(());
    }
    if a["confirm"] != true || a.to_string().len() > 262144 {
        return Err("Нужны confirm=true и запрос до 256 КиБ".into());
    }
    if name != "create_record"
        && !a["expected_version"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.len() <= 256)
    {
        return Err("Сначала прочитайте актуальную версию записи".into());
    }
    if name != "delete_record" {
        check_values(&a["values"])?;
        if a["values"].as_object().is_none_or(|m| m.is_empty())
            && a["sections"].as_object().is_none_or(|m| m.is_empty())
        {
            return Err("Нет данных для записи".into());
        }
        if let Some(sections) = a["sections"].as_object() {
            for (k, v) in sections {
                let rows = v.as_array().ok_or("Ожидается массив строк")?;
                if !ident(k) || rows.len() > 1000 {
                    return Err("Проверьте имя табличной части и число строк".into());
                }
                for row in rows {
                    check_values(row)?
                }
            }
        }
    }
    Ok(())
}

// Для совместимого внешнего сервиса используем только чтение через параметризованный
// пакет. Идентификаторы проверены до формирования текста, UUID передаётся параметром.
pub fn read_package(a: &Value) -> Value {
    let t = if a["object_type"] == "Document" {
        "Документ"
    } else {
        "Справочник"
    };
    let table = format!("{}.{}", t, a["object_name"].as_str().unwrap());
    let keys = fields(a);
    let list = keys
        .iter()
        .enumerate()
        .map(|(i, k)| format!("Т.{k} КАК F{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    json!({"query":format!("ВЫБРАТЬ РАЗРЕШЕННЫЕ {list} ИЗ {table} КАК Т ГДЕ Т.Ссылка = &Ид"),"row_limit":1,
        "parameters":{"Ид":{"type":"reference","value":{"type":table,"uuid":a["uuid"]}}}})
}
fn fields(a: &Value) -> Vec<&str> {
    a["fields"]
        .as_array()
        .map(|v| v.iter().filter_map(Value::as_str).collect())
        .unwrap_or_else(|| vec!["Ссылка", "ПометкаУдаления"])
}
pub fn from_package(a: &Value, p: &Value) -> Result<Value> {
    let s = &p["snapshots"][0];
    let row = s["rows"][0]
        .as_array()
        .ok_or("Запись не найдена или недоступна")?;
    let keys = fields(a);
    if s["rows_complete"] != true || row.len() != keys.len() {
        return Err("Неполный ответ 1С".into());
    }
    let values: serde_json::Map<String, Value> = keys
        .into_iter()
        .zip(row)
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect();
    Ok(json!({"uuid":a["uuid"],"values":values,"source":"query_package/1","version":null}))
}
pub fn compare(a: &Value, left: &Value, right: &Value) -> Result<Value> {
    let mut diff = vec![];
    for k in fields(a) {
        let x = left["values"].get(k).ok_or("Нет поля в первой записи")?;
        let y = right["values"].get(k).ok_or("Нет поля во второй записи")?;
        if x != y {
            diff.push(json!({"field":k,"left":x,"right":y}))
        }
    }
    Ok(
        json!({"uuid":a["uuid"],"other_uuid":a["other_uuid"],"differences":diff,"equal":diff.is_empty()}),
    )
}
