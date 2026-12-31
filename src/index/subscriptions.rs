use super::*;

impl Index {
    pub(crate) fn subscriptions(&self, a: &Value) -> Result<Value> {
        let scope = s(&a["extension"]);
        let name = s(&a["name"]).to_lowercase();
        let kind = metadata::kind(s(&a["object_type"])).to_lowercase();
        let mut kinds = BTreeSet::new();
        if let Some(ids) = self.lookup.get(&(scope.to_owned(), name.clone())) {
            for &i in ids {
                let obj = &self.objects[i];
                if s(&obj["name"]).to_lowercase() == name
                    && (kind.is_empty() || s(&obj["kind"]).to_lowercase() == kind)
                {
                    kinds.insert(s(&obj["kind"]).to_lowercase());
                }
            }
        }
        if kinds.is_empty() {
            return Err(format!(
                "Объект не найден: {}{}",
                if kind.is_empty() {
                    String::new()
                } else {
                    format!("{}.", s(&a["object_type"]))
                },
                s(&a["name"])
            ));
        }
        let mut sources = BTreeSet::new();
        for k in kinds {
            for suffix in ["", "ref", "object", "manager", "recordset"] {
                sources.insert(format!("{k}{suffix}"));
                sources.insert(format!("{k}{suffix}.{name}"));
            }
        }
        let mut types = vec![];
        let mut subscriptions = vec![];
        for obj in &self.objects {
            if s(&obj["extension"]) != scope {
                continue;
            }
            match s(&obj["kind"]) {
                "DefinedType" => types.push(obj),
                "EventSubscription" => subscriptions.push(obj),
                _ => {}
            }
        }
        let matches = |obj: &Value, known: &BTreeSet<String>| {
            obj["sources"].as_array().into_iter().flatten().any(|v| {
                let source = s(v);
                known.contains(source)
                    || (kind.is_empty()
                        && source
                            .split_once('.')
                            .is_some_and(|(k, n)| k != "definedtype" && n == name))
            })
        };
        // Замыкание в обратном направлении завершается и для циклических типов.
        loop {
            let count = sources.len();
            for obj in &types {
                if matches(obj, &sources) {
                    sources.insert(format!("definedtype.{}", s(&obj["name"]).to_lowercase()));
                }
            }
            if sources.len() == count {
                break;
            }
        }
        Ok(Value::Array(
            subscriptions
                .into_iter()
                .filter(|o| matches(o, &sources))
                .map(|o| json!({"name":o["name"],"event":o["event"],"handler":o["handler"]}))
                .collect(),
        ))
    }
}
