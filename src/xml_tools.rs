//! Локальные проверки подмножества инвариантов выгрузки. Без чтения файлов и XSD.
use super::*;
use roxmltree::Node;
use std::collections::HashSet;

fn field<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.children()
        .find(|c| c.has_tag_name(name))
        .and_then(|c| c.text())
        .unwrap_or("")
        .trim()
}

fn validate(kind: &str, text: &str) -> Result<Value> {
    let doc = dump::parse(text)?;
    let root = doc.root_element();
    let expected = match kind {
        "form" => "Form",
        "role" => "Rights",
        "skd" => "DataCompositionSchema",
        "meta" | "cfe" => "MetaDataObject",
        _ => return Err("kind: form, role, skd, meta или cfe".into()),
    };
    let mut errors = vec![];
    let mut count = 0;
    let mut issue = |node: Node<'_, '_>, message: &str| {
        count += 1;
        if errors.len() < 50 {
            errors.push(json!({"line":doc.text_pos_at(node.range().start).row,"message":message}));
        }
    };
    if !root.has_tag_name(expected) {
        issue(root, &format!("Ожидается корень {expected}"));
    } else if matches!(kind, "meta" | "cfe") {
        let objects: Vec<_> = root.children().filter(Node::is_element).collect();
        if objects.len() != 1 {
            issue(root, "Ожидался один объект метаданных")
        }
        for obj in objects {
            if obj
                .attribute("uuid")
                .and_then(|s| uuid::Uuid::parse_str(s).ok())
                .is_none()
            {
                issue(obj, "Отсутствует или неверен uuid объекта");
            }
            let props = obj.children().find(|n| n.has_tag_name("Properties"));
            if props.is_none_or(|n| field(n, "Name").is_empty()) {
                issue(obj, "Не задано Properties/Name")
            }
            if kind == "cfe"
                && (!obj.has_tag_name("Configuration")
                    || props.is_none_or(|n| field(n, "ConfigurationExtensionPurpose").is_empty()))
            {
                issue(
                    obj,
                    "Ожидалась Configuration расширения с ConfigurationExtensionPurpose",
                )
            }
        }
    } else {
        let mut keys = HashSet::new();
        let mut sets = 0;
        for node in root.descendants().filter(Node::is_element) {
            let tag = node.tag_name().name();
            let parent = node.parent().unwrap();
            let key = match (kind, tag) {
                ("role", "object") | ("role", "right") => {
                    if tag == "right"
                        && !matches!(field(node, "value"), "true" | "false" | "1" | "0")
                    {
                        issue(node, "Некорректное значение права")
                    }
                    field(node, "name")
                }
                ("skd", "dataSet") => {
                    sets += 1;
                    if node
                        .attribute(("http://www.w3.org/2001/XMLSchema-instance", "type"))
                        .is_some_and(|s| s.ends_with("DataSetQuery"))
                        && field(node, "query").is_empty()
                    {
                        issue(node, "Пустой запрос набора")
                    }
                    field(node, "name")
                }
                ("skd", "field") if parent.has_tag_name("dataSet") => field(node, "dataPath"),
                ("form", "Attribute" | "Command")
                    if parent.has_tag_name("Attributes") || parent.has_tag_name("Commands") =>
                {
                    if node
                        .attribute("id")
                        .is_none_or(|s| s.parse::<i64>().is_err())
                    {
                        issue(node, "Отсутствует или неверен id")
                    } else if !keys.insert((
                        parent.id(),
                        tag,
                        true,
                        node.attribute("id").unwrap().to_string(),
                    )) {
                        issue(node, "Повтор id")
                    }
                    node.attribute("name").unwrap_or("").trim()
                }
                _ => continue,
            };
            if key.is_empty() {
                issue(node, "Отсутствует имя или путь поля")
            } else if !keys.insert((parent.id(), tag, false, key.to_lowercase())) {
                issue(node, "Повтор имени или пути поля")
            }
        }
        if kind == "skd" && sets == 0 {
            issue(root, "Нет наборов данных")
        }
    }
    Ok(
        json!({"kind":kind,"valid":count==0,"error_count":count,"errors":errors,"scope":"structural_subset"}),
    )
}

pub fn call(name: &str, a: &Value) -> Result<Value> {
    let get = |key: &str| a[key].as_str().unwrap_or_default();
    let text = get("content");
    if name == "xml_validate" {
        return validate(get("kind"), text);
    }
    let doc = dump::parse(text)?;
    let parts: Vec<_> = get("path").trim_matches('/').split('/').collect();
    if parts.len() > 64 || parts.iter().any(|s| s.is_empty()) {
        return Err("Проверьте путь XML".into());
    }
    let mut nodes = vec![doc.root()];
    for part in parts {
        nodes = nodes
            .into_iter()
            .flat_map(|node| node.children())
            .filter(|c| c.has_tag_name(part))
            .collect();
    }
    let mut targets = nodes.into_iter().filter(|n| {
        n.children().count() == 1
            && n.first_child().is_some_and(|c| c.is_text())
            && n.text() == Some(get("expected"))
    });
    let target = targets.next().ok_or("Текст не найден или изменился")?;
    if targets.next().is_some() {
        return Err("Неоднозначная замена".into());
    }
    let value = get("replacement")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;");
    let mut output = text.to_owned();
    // Границы содержимого включают CDATA. Пропускаем > в кавычках атрибутов.
    let range = target.range();
    let element = &text[range.clone()];
    let mut quote = None;
    let start = element
        .char_indices()
        .find_map(|(i, c)| {
            if quote == Some(c) {
                quote = None
            } else if quote.is_none() {
                if matches!(c, '\'' | '"') {
                    quote = Some(c)
                } else if c == '>' {
                    return Some(i + 1);
                }
            }
            None
        })
        .ok_or("Не найдено начало значения")?;
    let end = element.rfind("</").ok_or("Не найден конец значения")?;
    output.replace_range(range.start + start..range.start + end, &value);
    let mut result = validate(get("kind"), &output)?;
    result["content"] = Value::String(output);
    Ok(result)
}
