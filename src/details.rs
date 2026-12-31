//! Дополнительные части выгрузки. Отсутствие файла не равно пустому составу.
use super::dump::{field, parse, read};
use super::*;
use roxmltree::Node;
use sha2::{Digest, Sha256};
use std::path::Path;

fn digest(data: &str) -> String {
    Sha256::digest(data.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn properties(n: Node<'_, '_>) -> Value {
    let mut props: Vec<Value> = n
        .attributes()
        .map(|a| json!({"name":a.name(),"value":a.value()}))
        .collect();
    for el in n.children().filter(Node::is_element) {
        let key = el.tag_name().name();
        if let Some(v) = el.text().map(str::trim).filter(|s| !s.is_empty()) {
            props.push(json!({"name":key,"value":v}))
        }
        for item in el.children().filter(|n| n.has_tag_name("item")) {
            let lang = field(item, "lang");
            let value = field(item, "content");
            if !lang.is_empty() {
                props.push(json!({"name":format!("{key}.{lang}"),"value":value}))
            }
        }
    }
    json!(props)
}
fn page(a: &Value, prefix: &str, items: Vec<Value>) -> Value {
    let offset = a[format!("{prefix}_offset")].as_u64().unwrap_or(0) as usize;
    let limit = a[format!("{prefix}_limit")].as_u64().unwrap_or(50) as usize;
    let total = items.len();
    json!({"status":"ok","offset":offset,"limit":limit,"total":total,"items":items.into_iter().skip(offset).take(limit).collect::<Vec<_>>()})
}
fn external(root: &Path, obj: &Path, kind: &str, a: &Value) -> Value {
    let (file, tag) = match kind {
        "exchange_content" => ("Content.xml", "ExchangePlanContent"),
        "schedule" => ("Schedule.xml", "JobSchedule"),
        _ => ("Predefined.xml", "PredefinedData"),
    };
    // Имя файла и каталог объекта берём из уже найденного XML, без путей из запроса.
    let path = obj.with_extension("").join("Ext").join(file);
    if matches!(path.try_exists(), Ok(false)) {
        return json!({"status":"missing"});
    }
    if !path.starts_with(root) || !path.canonicalize().is_ok_and(|p| p == path) {
        return json!({"status":"unavailable"});
    }
    let Ok(data) = read(&path) else {
        return json!({"status":"unavailable"});
    };
    let Ok(xml) = parse(&data) else {
        return json!({"status":"invalid"});
    };
    let r = xml.root_element();
    if !r.has_tag_name(tag) {
        return json!({"status":"unsupported"});
    }
    let mut result = if kind == "schedule" {
        let Some(schedule) = r.children().find(|n| n.has_tag_name("Schedule")) else {
            return json!({"status":"unsupported"});
        };
        let details: Vec<_> = schedule
            .descendants()
            .filter(|n| n.has_tag_name("DetailedDailySchedule"))
            .map(properties)
            .collect();
        json!({"status":"ok","properties":properties(schedule),"detailed_daily_schedules":details})
    } else {
        let mut items = vec![];
        for item in r.descendants().filter(|n| n.has_tag_name("Item")) {
            if kind == "exchange_content" {
                items.push(json!({"metadata":field(item,"Metadata"),"auto_record":field(item,"AutoRecord")}));
            } else {
                let parent = item
                    .ancestors()
                    .skip(1)
                    .find(|n| n.has_tag_name("Item"))
                    .map(|p| field(p, "Name"));
                let types: Vec<_> = item
                    .children()
                    .filter(|c| c.has_tag_name("Type"))
                    .flat_map(|t| t.children())
                    .filter(|t| t.has_tag_name("Type") || t.has_tag_name("TypeSet"))
                    .filter_map(|n| n.text())
                    .collect();
                items.push(json!({"name":field(item,"Name").trim(),"code":field(item,"Code"),"description":field(item,"Description"),"is_folder":matches!(field(item,"IsFolder"),"1"|"true"),"parent":parent,"types":types}));
            }
        }
        page(a, kind, items)
    };
    result["sha256"] = json!(digest(&data));
    result["path"] = json!(
        path.strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    );
    result
}
pub fn extend(
    summary: &mut Value,
    p: Node<'_, '_>,
    root: &Path,
    path: &Path,
    data: &str,
    a: &Value,
) {
    summary["properties"] = properties(p);
    summary["sha256"] = json!(digest(data));
    let obj = p.parent_element().unwrap();
    match obj.tag_name().name() {
        "CommonAttribute" => {
            if let Some(content) = p.children().find(|n| n.has_tag_name("Content")) {
                let items=content.children().filter(|n|n.has_tag_name("Item")).map(|i|json!({"metadata":field(i,"Metadata"),"use":field(i,"Use"),"conditional_separation":field(i,"ConditionalSeparation")})).collect();
                summary["common_content"] = page(a, "common_content", items)
            }
        }
        "HTTPService" => {
            let mut templates = vec![];
            for t in obj.descendants().filter(|n| n.has_tag_name("URLTemplate")) {
                let Some(props) = t.children().find(|c| c.has_tag_name("Properties")) else {
                    continue;
                };
                let methods:Vec<_>=t.descendants().filter(|n|n.has_tag_name("Method")).filter_map(|n|n.children().find(|c|c.has_tag_name("Properties"))).map(|m|json!({"name":field(m,"Name"),"http_method":field(m,"HTTPMethod"),"handler":field(m,"Handler")})).collect();
                templates.push(json!({"name":field(props,"Name"),"template":field(props,"Template"),"methods":methods}))
            }
            summary["url_templates"] = json!(templates)
        }
        "WebService" => {
            let ops: Vec<_> = obj
                .descendants()
                .filter(|n| n.has_tag_name("Operation"))
                .filter_map(|n| n.children().find(|c| c.has_tag_name("Properties")))
                .map(|m| json!({"name":field(m,"Name"),"procedure":match field(m,"ProcedureName"){""=>field(m,"Procedure"),name=>name}}))
                .collect();
            summary["operations"] = json!(ops)
        }
        kind => {
            let part = match kind {
                "ExchangePlan" => "exchange_content",
                "ScheduledJob" => "schedule",
                "Catalog"
                | "ChartOfAccounts"
                | "ChartOfCharacteristicTypes"
                | "ChartOfCalculationTypes" => "predefined",
                _ => return,
            };
            summary[part] = external(root, path, part, a)
        }
    }
}
