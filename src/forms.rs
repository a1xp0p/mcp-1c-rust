//! Структура управляемой формы. Отличаем родителя в дереве элементов
//! от владельца события, сохраняем привязки данных и имена команд.
use super::{dump::field, *};
use roxmltree::{Document, Node};
pub fn props(n: Node<'_, '_>) -> Value {
    let mut value = json!({});
    for c in n.children().filter(Node::is_element) {
        let key = c.tag_name().name();
        if let Some(s) = c.text().map(str::trim).filter(|s| !s.is_empty()) {
            value[key] = json!(s)
        }
        let mut texts = c
            .children()
            .filter(|x| x.has_tag_name("item"))
            .map(|x| (field(x, "lang"), field(x, "content")))
            .filter(|(_, s)| !s.is_empty())
            .peekable();
        if let Some((_, first)) = texts.peek().copied() {
            value[key] = json!(
                texts
                    .find(|(lang, _)| *lang == "ru")
                    .map(|(_, s)| s)
                    .unwrap_or(first)
            )
        }
    }
    value
}
pub fn types<'a>(n: Node<'a, '_>) -> Vec<&'a str> {
    n.children()
        .filter(|c| c.has_tag_name("Type") || c.has_tag_name("ValueType"))
        .flat_map(|t| t.descendants())
        .filter(|c| {
            c.has_tag_name("Type") || c.has_tag_name("TypeSet") || c.has_tag_name("ValueType")
        })
        .filter_map(|c| c.text().map(str::trim))
        .filter(|s| !s.is_empty())
        .collect()
}
fn owner<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    n.ancestors()
        .skip(1)
        .filter(|c| !c.has_tag_name("Event"))
        .find_map(|c| c.attribute("name"))
}
pub fn describe(doc: &Document, form: &str) -> Result<Value> {
    let root = doc.root_element();
    if !root.has_tag_name("Form") {
        return Err("Ожидался XML управляемой формы".into());
    }
    let mut out = json!({"form":form,"properties":props(root),"elements":[],"service_elements":[],"attributes":[],"parameters":[],"commands":[],"events":[],"dynamic_lists":[]});
    for n in root.descendants().filter(Node::is_element) {
        let tag = n.tag_name().name();
        let parent = owner(n);
        if tag == "Event" {
            out["events"].as_array_mut().unwrap().push(json!({"owner":parent,"event":n.attribute("name"),"handler":n.text().map(str::trim),"call_type":n.attribute("callType").or(n.attribute("calltype"))}));
            continue;
        }
        if tag == "DynamicList"
            || tag == "Settings" && n.attributes().any(|a| a.value().contains("DynamicList"))
        {
            out["dynamic_lists"]
                .as_array_mut()
                .unwrap()
                .push(json!({"attribute":parent,"properties":props(n)}))
        }
        let Some(name) = n.attribute("name") else {
            continue;
        };
        let section = match tag {
            "Attribute" | "Column" => "attributes",
            "Parameter" => "parameters",
            "Command" => "commands",
            // Платформа создаёт эти вспомогательные узлы автоматически.
            "AutoCommandBar"
            | "ExtendedTooltip"
            | "ContextMenu"
            | "SearchStringAddition"
            | "SearchControlAddition"
            | "ViewStatusAddition" => "service_elements",
            _ => "elements",
        };
        let mut item = json!({"kind":tag,"name":name,"id":n.attribute("id"),"parent":parent,"properties":props(n),"types":types(n)});
        for (key, xml) in [
            ("data_path", "DataPath"),
            ("command", "CommandName"),
            ("action", "Action"),
            ("title", "Title"),
            ("main", "MainAttribute"),
            ("tooltip", "ToolTip"),
        ] {
            if !item["properties"][xml].is_null() {
                item[key] = item["properties"][xml].clone()
            }
        }
        if let Some(action) = n.children().find(|c| c.has_tag_name("Action")) {
            item["call_type"] = json!(action.attribute("callType"))
        }
        out[section].as_array_mut().unwrap().push(item);
    }
    Ok(out)
}
