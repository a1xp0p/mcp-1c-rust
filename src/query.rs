use super::*;
use std::collections::BTreeSet;
// Массив дат передаём отдельным полем протокола. Старый обработчик не должен
// выполнить запрос со строками вместо дат и вернуть правдоподобный неверный итог.
pub fn prepare(a: &mut Value) -> Result<usize> {
    let mut dates = 0;
    let mut names = BTreeSet::new();
    for (key, v) in a["parameters"].as_object().into_iter().flatten() {
        if !names.insert(key.to_lowercase()) {
            return Err("Параметр задан дважды".into());
        }
        if let Some(map) = v.as_object() {
            if let Some(raw) = map.get("date_array") {
                let items = raw.as_array().ok_or("Ожидался массив дат")?;
                if map.len() != 1
                    || items.is_empty()
                    || !items.iter().all(|d| d.as_str().is_some_and(valid_date))
                {
                    return Err("Проверьте массив дат".into());
                }
                dates += 1;
            } else {
                let mut types = ["catalog_name", "document_name"]
                    .into_iter()
                    .filter(|k| v[*k].as_str().is_some_and(|s| !s.trim().is_empty()));
                if map.len() != 2
                    || types.next().is_none()
                    || v["uuid"]
                        .as_str()
                        .is_none_or(|u| !uuid::Uuid::parse_str(u).is_ok_and(|id| !id.is_nil()))
                {
                    return Err("Для ссылки укажите catalog_name или document_name и uuid".into());
                }
            }
        } else if v
            .as_array()
            .is_some_and(|items| items.iter().any(|x| x.is_array() || x.is_object()))
        {
            return Err("Вложенный массив параметров не поддерживается".into());
        }
    }
    if dates > 0 {
        let query = a.as_object_mut().unwrap().remove("query").unwrap();
        a["date_array_query"] = query
    }
    Ok(dates)
}
pub(crate) fn valid_date(s: &str) -> bool {
    if !s.is_ascii() || !matches!(s.len(), 10 | 19) {
        return false;
    }
    let iso = format!("{}{}Z", s, if s.len() == 10 { "T00:00:00" } else { "" });
    time::OffsetDateTime::parse(&iso, &time::format_description::well_known::Rfc3339).is_ok()
}
pub fn checked(value: Value, dates: usize) -> Result<Value> {
    if dates > 0 && value["date_arrays_applied"] != dates {
        return Err("Обработчик не подтвердил применение массивов дат".into());
    }
    Ok(value)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_require_confirmation() {
        let mut a =
            json!({"query":"SELECT 1","parameters":{"Dates":{"date_array":["2024-02-29"]}}});
        assert_eq!(prepare(&mut a).unwrap(), 1);
        assert!(a.get("query").is_none());
        assert!(checked(json!({"rows":[]}), 1).is_err());
        assert!(checked(json!({"date_arrays_applied":1}), 1).is_ok());
        assert!(!valid_date("2025-02-29"))
    }
}
