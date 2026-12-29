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
// Протокол выбирается до отправки. Отказ или потеря ответа никогда не запускают второй пакет.
pub fn prepare(a: &mut Value) -> Result<()> {
    let legacy = match a["protocol"].as_str().unwrap_or("query_package/1") {
        "legacy" => true,
        "query_package/1" => false,
        _ => return Err("Укажите query_package/1 или legacy".into()),
    };
    if legacy {
        return prepare_legacy(a);
    }
    let raw = a["query"].as_str().ok_or("Укажите текст запроса")?;
    if raw.len() > 65536 {
        return Err("Текст пакета больше 64 КиБ".into());
    }
    let parts = split(raw)?;
    if let Some(ids) = a["result_indices"].as_array() {
        let mut prev = None;
        if ids.len() > 8 {
            return Err("Не более восьми снимков".into());
        }
        for id in ids {
            let n = id.as_u64().ok_or("Индекс должен быть целым")?;
            if n >= parts.len() as u64 || prev.is_some_and(|p| n <= p) {
                return Err("Нужны возрастающие индексы операторов с нуля".into());
            }
            prev = Some(n)
        }
    }
    let mut validation = a.clone();
    // Поддерживаем оба языка обозначения ссылок без изменения имён реквизитов и значений.
    if let Some(params) = validation
        .get_mut("parameters")
        .and_then(Value::as_object_mut)
    {
        for p in params.values_mut() {
            if let Some((kind, id)) = p["value"]["type"].as_str().and_then(|v| v.split_once('.')) {
                let type_name = format!("{}.{id}", metadata::kind(kind));
                p["value"]["type"] = json!(type_name);
            }
        }
    }
    validation.as_object_mut().unwrap().remove("result_indices");
    prepare_legacy(&mut validation)?;
    let mut params = vec![];
    let mut names = BTreeSet::new();
    for (name, p) in validation["parameters"]
        .as_object()
        .ok_or("Ожидался объект параметров")?
    {
        if !names.insert(name.to_lowercase()) {
            return Err("Повтор параметра".into());
        }
        let mut v = p.clone();
        if let Some((kind, id)) = p["value"]["type"].as_str().and_then(|t| t.split_once('.')) {
            let russian = match kind {
                "Catalog" => "Справочник",
                "Document" => "Документ",
                "Enum" => "Перечисление",
                _ => return Err("Недоступный ссылочный тип".into()),
            };
            v["value"]["type"] = json!(format!("{russian}.{id}"));
            if let Some(id) = p["value"]["uuid"].as_str() {
                v["value"]["uuid"] = json!(id.to_ascii_lowercase())
            }
        }
        if v["type"] == "null" {
            v = json!({"type":"null"})
        }
        if v["type"] == "date"
            && let Some(s) = v["value"].as_str()
            && s.len() == 10
        {
            v["value"] = json!(format!("{s}T00:00:00"))
        }
        params.push(json!({"name":name,"value":v}));
    }
    if params.len() > 64 {
        return Err("Не более 64 параметров".into());
    }
    a.as_object_mut().unwrap().remove("protocol");
    a["run_id"] = json!(uuid::Uuid::new_v4().to_string());
    a["parameters"] = json!(params);
    a["row_limit"] = validation["row_limit"].clone();
    a["timeout"] = validation["timeout"].clone();
    if a.to_string().len() > 524288 {
        return Err("Пакет больше 512 КиБ".into());
    }
    Ok(())
}
// Отдельный CFE из поставки принимает уже разделённые операторы. Нумерация
// остаётся общей с query_package/1, включая создание временных таблиц.
pub fn prepare_distribution(a: &mut Value) -> Result<()> {
    let ids = a.get("result_indices").cloned();
    let mut params = json!({});
    for pair in a["parameters"].as_array().ok_or("Нет параметров")? {
        let name = pair["name"].as_str().ok_or("Нет имени параметра")?;
        let mut v = pair["value"].clone();
        if let Some((kind, id)) = v["value"]["type"].as_str().and_then(|s| s.split_once('.')) {
            v["value"]["type"] = json!(format!("{}.{id}", metadata::kind(kind)));
        }
        params[name] = v;
    }
    a["parameters"] = params;
    a.as_object_mut()
        .ok_or("Нет пакета")?
        .remove("result_indices");
    prepare_legacy(a)?;
    let tables = a["tables"].as_array().ok_or("Нет списка таблиц")?;
    let selected = ids.unwrap_or_else(|| json!(tables.last().into_iter().collect::<Vec<_>>()));
    if selected
        .as_array()
        .is_none_or(|v| v.iter().any(|id| !tables.contains(id)))
    {
        return Err("Для выдачи выберите операторы с табличным результатом".into());
    }
    a["result_indices"] = selected;
    Ok(())
}
fn prepare_legacy(a: &mut Value) -> Result<()> {
    let raw = a["query"].as_str().ok_or("Укажите текст запроса")?;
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
// Сохраняем типизированные ячейки как есть. Проверяем привязку ответа к вызову и порядок снимков.
pub fn response(v: Value, a: &Value) -> Result<Value> {
    if a.get("run_id").is_some() {
        if v["contract_version"] != "query_package/1" {
            return Err("Неожиданный протокол пакета, повтор не выполнялся".into());
        }
        if !v["error"].is_null()
            || !matches!(v["status"].as_str(), Some("ok" | "partial" | "truncated"))
        {
            let safe = |k: &str| {
                v["error"][k]
                    .as_str()
                    .filter(|s| {
                        s.len() <= 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    })
                    .unwrap_or("unknown")
            };
            return Err(format!(
                "query_package/1 code={} stage={} execution_state={} retry={}",
                safe("code"),
                safe("stage"),
                safe("execution_state"),
                safe("retry")
            ));
        }
        if v["run_id"] != a["run_id"] || v["lifecycle"]["manager"] != "closed" {
            return Err("Не подтверждены идентификатор пакета или закрытие менеджера ВТ".into());
        }
        let rows = v["snapshots"].as_array().ok_or("Нет снимков пакета")?;
        let ids = a["result_indices"].as_array().cloned().unwrap_or_else(|| {
            v["last_table_statement_index"]
                .as_u64()
                .map(|n| vec![json!(n)])
                .unwrap_or_default()
        });
        if rows.len() != ids.len() {
            return Err("Неполный набор снимков".into());
        }
        let mut count = 0;
        for (r, id) in rows.iter().zip(ids) {
            let cells = r["rows"].as_array().ok_or("Нет строк снимка")?;
            let width = r["columns"].as_array().ok_or("Нет колонок снимка")?.len();
            count += cells.len();
            if r["statement_index"] != id
                || r["returned_rows"] != cells.len()
                || cells.len() as u64 > a["row_limit"].as_u64().unwrap()
                || count > 2000
                || cells.iter().any(|row| {
                    row.as_array().is_none_or(|c| {
                        c.len() != width || c.iter().any(|v| !v["type"].is_string())
                    })
                })
            {
                return Err("Неверный индекс, размер или тип строки снимка".into());
            }
        }
        return Ok(v);
    }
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
// Каждый SELECT имеет собственную область имён. Неполные сведения о типах не считаются успехом.
struct Source {
    fields: Fields,
    object: Option<Value>,
}
struct Check<F> {
    resolve: F,
    temp: BTreeMap<String, Fields>,
    errors: Vec<Value>,
    unknown: Vec<Value>,
    statement: usize,
}
fn virtual_allowed(kind: &str, v: &str) -> bool {
    match v {
        "остатки"
        | "обороты"
        | "остаткииобороты"
        | "balance"
        | "turnovers"
        | "balanceandturnovers" => matches!(kind, "AccumulationRegister" | "AccountingRegister"),
        "срезпоследних" | "срезпервых" | "slicelast" | "slicefirst" => {
            kind == "InformationRegister"
        }
        "движенияссубконто" | "оборотыдткт" | "субконто" => {
            kind == "AccountingRegister"
        }
        "фактическийпериоддействия" | "данныеграфика" => {
            kind == "CalculationRegister"
        }
        _ => false,
    }
}
fn keyword(k: &str) -> bool {
    matches!(
        k,
        "где"
            | "where"
            | "как"
            | "as"
            | "по"
            | "on"
            | "и"
            | "или"
            | "не"
            | "and"
            | "or"
            | "not"
            | "в"
            | "in"
            | "есть"
            | "is"
            | "null"
            | "истина"
            | "ложь"
            | "true"
            | "false"
            | "между"
            | "between"
            | "подобно"
            | "like"
            | "левое"
            | "left"
            | "внутреннее"
            | "inner"
            | "правое"
            | "right"
            | "полное"
            | "full"
            | "соединение"
            | "join"
            | "упорядочить"
            | "сгруппировать"
            | "order"
            | "group"
            | "итоги"
            | "индексировать"
            | "имеющие"
            | "having"
            | "выбор"
            | "когда"
            | "тогда"
            | "иначе"
            | "конец"
            | "ссылка"
            | "refs"
    )
}
impl<F: Fn(&str) -> Option<Value>> Check<F> {
    fn check_path(&mut self, src: &Source, parts: &[&str], line: usize, alias: &str) {
        let mut next = None;
        for (i, &part) in parts.iter().enumerate() {
            let current = next.as_ref().unwrap_or(src);
            if part == "*" {
                return;
            }
            if current.fields.contains("*") {
                self.unknown.push(json!({"line":line,"reason":"wildcard"}));
                return;
            }
            if !current.fields.contains(part) {
                self.errors.push(
                    json!({"query":self.statement,"line":line,"alias":alias,"unknown_field":part}),
                );
                return;
            }
            if i + 1 == parts.len() {
                return;
            }
            if matches!(part, "ссылка" | "ref") {
                continue;
            }
            let target = current.object.as_ref().and_then(|v| {
                let field = v["fields"]
                    .as_array()?
                    .iter()
                    .find(|f| f["name"].as_str().is_some_and(|s| s.to_lowercase() == part))?;
                let types = field["types"].as_array()?;
                if types.len() != 1 {
                    return None;
                }
                let ty = types[0].as_str()?.rsplit(':').next()?.replace("Ref.", ".");
                (self.resolve)(&ty)
            });
            let Some(v) = target else {
                self.unknown
                    .push(json!({"line":line,"reason":"reference_type","field":part}));
                return;
            };
            next = Some(Source {
                fields: names(&v, ""),
                object: Some(v),
            });
        }
    }
    fn select(&mut self, t: &[Token], depth: usize) -> Result<Fields> {
        if depth > 20 {
            return Err("Слишком глубокая вложенность запроса".into());
        }
        let n = self.statement;
        let mut aliases = BTreeMap::<String, Source>::new();
        let mut skip = BTreeSet::new();
        let mut i = 1;
        let mut from = t.len();
        while i < t.len() {
            if w(t, i) == "(" && matches!(w(t, i + 1), "выбрать" | "select") {
                let end = closing(t, i)?;
                self.select(&t[i + 1..end], depth + 1)?;
                skip.extend(i..=end);
                i = end + 1;
                continue;
            }
            if matches!(w(t, i), "объединить" | "union") {
                let j = i + 1 + usize::from(matches!(w(t, i + 1), "все" | "all"));
                if j >= t.len() {
                    return Err("Нет второй выборки".into());
                }
                self.select(&t[j..], depth + 1)?;
                skip.extend(i..t.len());
                break;
            }
            if !matches!(w(t, i), "из" | "from" | "соединение" | "join") {
                i += 1;
                continue;
            }
            from = from.min(i);
            let first = w(t, i + 1);
            let mut end = i + 2;
            let mut alias = first;
            let source = if first == "(" {
                let right = closing(t, i + 1)?;
                end = right + 1;
                let fields = self.select(&t[i + 2..right], depth + 1)?;
                Some(Source {
                    fields,
                    object: None,
                })
            } else if w(t, end) == "." {
                alias = w(t, end + 1);
                end += 2;
                let id = format!("{}.{}", metadata::kind(first), alias);
                let mut virt = "";
                if w(t, end) == "." {
                    virt = w(t, end + 1);
                    end += 2
                }
                if let Some(obj) = (self.resolve)(&id) {
                    let kind = obj["kind"].as_str().unwrap_or("");
                    let section = obj["fields"].as_array().unwrap().iter().any(|f| {
                        f["kind"] == "TabularSection"
                            && f["name"].as_str().is_some_and(|s| s.to_lowercase() == virt)
                    });
                    if !virt.is_empty() && !virtual_allowed(kind, virt) && !section {
                        self.errors
                            .push(json!({"query":n,"line":t[i].line,"unknown_virtual":virt}));
                    }
                    let mut fields = names(&obj, virt);
                    if section {
                        fields = ["ссылка", "номерстроки", "ref", "linenumber"]
                            .into_iter()
                            .map(str::to_string)
                            .collect();
                        for f in obj["fields"].as_array().unwrap() {
                            if f["parent"]
                                .as_str()
                                .is_some_and(|s| s.to_lowercase() == virt)
                            {
                                fields.insert(f["name"].as_str().unwrap_or("").to_lowercase());
                            }
                        }
                    }
                    Some(Source {
                        fields,
                        object: Some(obj),
                    })
                } else {
                    self.errors
                        .push(json!({"query":n,"line":t[i].line,"unknown_table":id}));
                    None
                }
            } else if let Some(fields) = self.temp.get(first) {
                Some(Source {
                    fields: fields.clone(),
                    object: None,
                })
            } else {
                self.errors
                    .push(json!({"query":n,"line":t[i].line,"unknown_table":first}));
                None
            };
            let p = after(t, end);
            if identifier(w(t, p))
                && (matches!(w(t, p.saturating_sub(1)), "как" | "as") || !keyword(w(t, p)))
                && !matches!(w(t, p), "объединить" | "union")
            {
                alias = w(t, p);
                end = p + 1
            } else {
                end = p
            }
            if let Some(source) = source {
                aliases.insert(alias.to_owned(), source);
            }
            skip.extend(i..end);
            i = end;
        }
        let mut columns = Fields::new();
        let mut condition = false;
        let mut into_name = None;
        let mut i = 1;
        while i < t.len() {
            if skip.contains(&i) {
                i += 1;
                continue;
            }
            let k = w(t, i);
            let prev = w(t, i - 1);
            let after = w(t, i + 1);
            if matches!(k, "где" | "where" | "on" | "по" | "having" | "имеющие") {
                condition = true
            }
            if matches!(
                k,
                "упорядочить" | "сгруппировать" | "group" | "order" | "итоги"
            ) {
                condition = false
            }
            if matches!(k, "поместить" | "into") {
                into_name = Some(after);
                i += 2;
                continue;
            }
            if i < from
                && (matches!(prev, "как" | "as")
                    || matches!(after, "," | "из" | "from" | "поместить" | "into" | ""))
            {
                columns.insert(k.to_owned());
            }
            if !identifier(k) || matches!(prev, "." | "&" | "как" | "as") || after == "(" {
                i += 1;
                continue;
            }
            let mut parts = vec![];
            let mut j = i + 1;
            while w(t, j) == "." {
                parts.push(w(t, j + 1));
                j += 2
            }
            if !parts.is_empty() {
                if let Some(src) = aliases.get(k) {
                    self.check_path(src, &parts, t[i].line, k)
                } else if aliases.len() == 1 && aliases.values().next().unwrap().fields.contains(k)
                {
                    parts.insert(0, k);
                    self.check_path(aliases.values().next().unwrap(), &parts, t[i].line, "")
                } else if !aliases.is_empty() {
                    self.errors
                        .push(json!({"query":n,"line":t[i].line,"unknown_alias":k}));
                }
                if i < from && !matches!(w(t, j), "как" | "as") {
                    columns.insert(w(t, j - 1).into());
                }
                i = j;
                continue;
            }
            let simple = i < from
                && matches!(prev, "выбрать" | "select" | ",")
                && matches!(
                    after,
                    "из" | "from" | "как" | "as" | "поместить" | "into" | ","
                );
            if (simple || condition)
                && !keyword(k)
                && !aliases.is_empty()
                && !aliases.contains_key(k)
            {
                let count = aliases
                    .values()
                    .filter(|s| s.fields.contains(k) || s.fields.contains("*"))
                    .count();
                if count == 0 {
                    self.errors
                        .push(json!({"query":n,"line":t[i].line,"unknown_field":k}))
                }
                if count > 1 {
                    self.unknown
                        .push(json!({"query":n,"line":t[i].line,"ambiguous":k}))
                }
            }
            i += 1;
        }
        if let Some(name) = into_name {
            self.temp.insert(name.to_owned(), columns.clone());
        }
        Ok(columns)
    }
}
fn closing(t: &[Token], start: usize) -> Result<usize> {
    let mut depth = 0;
    for (i, x) in t.iter().enumerate().skip(start) {
        match x.word.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Ok(i);
                }
            }
            _ => {}
        }
    }
    Err("Не закрыта вложенная выборка".into())
}
pub fn validate(a: &Value, resolve: impl Fn(&str) -> Option<Value>) -> Result<Value> {
    let parts = split(a["query"].as_str().unwrap())?;
    let mut c = Check {
        resolve,
        temp: BTreeMap::new(),
        errors: vec![],
        unknown: vec![],
        statement: 0,
    };
    for (n, t) in parts.iter().enumerate() {
        c.statement = n;
        c.select(t, 0)?;
    }
    let status = if !c.errors.is_empty() {
        "errors"
    } else if !c.unknown.is_empty() {
        "unchecked"
    } else {
        "no_findings"
    };
    Ok(
        json!({"executed":false,"statements":parts.len(),"temporary":c.temp.keys().collect::<Vec<_>>(),"diagnostics":c.errors,"unchecked":c.unknown,"status":status,"analysis":"static"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_keeps_literals_and_indices() {
        let mut a = json!({"query":"// test\nВЫБРАТЬ \";\" КАК Символ; SELECT 1 INTO T; SELECT 2;","row_limit":1000,"parameters":{"n":{"type":"number","value":"-7.12"},"link":{"type":"reference","value":{"type":"Document.Test","uuid":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"}}}});
        prepare_legacy(&mut a).unwrap();
        assert_eq!(a["statements"][0], "ВЫБРАТЬ \";\" КАК Символ");
        assert_eq!(a["tables"], json!([0, 2]));
        assert_eq!(a["result_indices"], json!([1]));
        assert!(response(json!({"results":[{"index":0,"rows":[]}]}), &a).is_err());
        let mut empty = json!({"query":"SELECT 1","result_indices":[]});
        prepare(&mut empty).unwrap();
        assert_eq!(empty["result_indices"], json!([]));
    }
    #[test]
    fn distribution_keeps_statement_numbers() {
        for (ids, expected) in [
            (None, json!([2])),
            (Some(json!([])), json!([])),
            (Some(json!([1, 2])), json!([1, 2])),
        ] {
            let mut a = json!({"query":"SELECT &N AS X INTO T; SELECT X FROM T; SELECT 11","parameters":{"N":{"type":"number","value":"7"}}});
            if let Some(ids) = ids {
                a["result_indices"] = ids;
            }
            prepare(&mut a).unwrap();
            prepare_distribution(&mut a).unwrap();
            assert_eq!(a["result_indices"], expected);
            assert_eq!(a["parameters"]["N"]["value"], "7");
            assert_eq!(a["statements"].as_array().unwrap().len(), 3);
        }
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
