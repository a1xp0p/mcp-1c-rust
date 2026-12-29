//! Снимок списка файлов разделяют все инструменты одной базы.
use super::*;
use crate::index::Index;
use roxmltree::{Document, Node};
use std::sync::{Arc, Mutex};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
#[derive(Clone)]
pub struct Dump(
    PathBuf,
    Arc<Mutex<Option<Arc<Index>>>>,
    Arc<Mutex<String>>,
    Arc<Mutex<()>>,
    pub(crate) Arc<sessions::Sessions>,
    Option<PathBuf>,
    pub(crate) reports::Reports,
);
pub(crate) fn read(path: &Path) -> Result<String> {
    if !path.canonicalize().is_ok_and(|p| p == path) {
        return Err("Путь изменён после индексации".into());
    }
    let mut s = String::new();
    fs::File::open(path)
        .map_err(|_| "Файл выгрузки недоступен")?
        .take(16 * 1024 * 1024 + 1)
        .read_to_string(&mut s)
        .map_err(|_| "Ожидался файл UTF-8")?;
    if s.len() > 16 * 1024 * 1024 {
        return Err("Файл выгрузки больше 16 МиБ".into());
    }
    Ok(s)
}
pub(crate) fn parse(s: &str) -> Result<Document<'_>> {
    Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 500000,
            ..Default::default()
        },
    )
    .map_err(|_| "Ошибка XML выгрузки".into())
}
pub(crate) fn field<'a>(n: Node<'a, '_>, key: &str) -> &'a str {
    n.children()
        .find(|c| c.has_tag_name(key))
        .and_then(|c| c.text())
        .unwrap_or_default()
}
fn info(doc: &Document) -> Result<Value> {
    let p = doc
        .descendants()
        .find(|n| n.has_tag_name("Configuration"))
        .and_then(|c| c.children().find(|n| n.has_tag_name("Properties")))
        .ok_or("Не найдена Configuration в XML")?;
    Ok(json!({"name":field(p,"Name"),"version":field(p,"Version"),"vendor":field(p,"Vendor")}))
}
fn files(root: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    let mut stack = vec![root.to_owned()];
    let mut xml = vec![];
    let mut bsl = vec![];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(dir).map_err(|_| "Каталог недоступен")? {
            let e = e.map_err(|_| "Ошибка каталога")?;
            let t = e.file_type().map_err(|_| "Ошибка файла")?;
            if t.is_symlink() {
                continue;
            }
            let path = e.path();
            if !path.canonicalize().is_ok_and(|p| p == path) {
                continue;
            }
            if t.is_dir() {
                stack.push(path)
            } else if t.is_file()
                && let Some(ext) = path.extension()
            {
                if ext.eq_ignore_ascii_case("xml") || ext.eq_ignore_ascii_case("mdo") {
                    xml.push(path)
                } else if ext.eq_ignore_ascii_case("bsl") {
                    bsl.push(path)
                }
            }
        }
    }
    xml.sort();
    bsl.sort();
    Ok((xml, bsl))
}
impl Dump {
    pub fn open(root: &Path) -> Result<Self> {
        let root = if root.join("src/Configuration/Configuration.mdo").is_file()
            && !root.join("Configuration.xml").is_file()
        {
            root.join("src")
        } else {
            root.to_owned()
        };
        let d = Self(
            root.canonicalize().map_err(|_| "Проверьте папку XML")?,
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
            None,
            Default::default(),
        );
        if d.0.join("Configuration.xml").is_file() {
            d.config(&d.0)?;
        } else if !d.0.join("Configuration/Configuration.mdo").is_file()
            && d.snapshot(false)?.layout.entries.is_empty()
        {
            return Err("Нет Configuration.xml или вложенных расширений".into());
        }
        Ok(d)
    }
    pub fn with_index(mut self, dir: &Path) -> Self {
        self.5 = Some(dir.to_owned());
        self.1 = Default::default();
        self
    }
    fn config(&self, root: &Path) -> Result<String> {
        let config = root
            .join("Configuration.xml")
            .canonicalize()
            .map_err(|_| "Нет Configuration.xml")?;
        if !config.starts_with(&self.0) {
            return Err("Ссылка за пределы выгрузки".into());
        }
        let data = read(&config)?;
        info(&parse(&data)?)?;
        Ok(data)
    }
    // Снимок заменяется после завершения обхода. У параллельных читателей остаётся их версия.
    fn snapshot(&self, reload: bool) -> Result<Arc<Index>> {
        if !reload && let Some(idx) = self.1.lock().map_err(|_| "Индекс недоступен")?.clone()
        {
            return Ok(idx);
        }
        let _build = self.3.lock().map_err(|_| "Ошибка сборки индекса")?;
        let mut guard = self.1.lock().map_err(|_| "Индекс недоступен")?.clone();
        if reload || guard.is_none() {
            let (xml, bsl) = files(&self.0)?;
            if self.0.join("Configuration.xml").is_file() {
                self.config(&self.0)?;
            }
            let next = Index::build(&self.0, xml, bsl, guard.as_deref(), self.5.as_deref())?;
            guard = Some(Arc::new(next));
            *self.1.lock().map_err(|_| "Индекс недоступен")? = guard.clone();
        }
        Ok(guard.as_ref().unwrap().clone())
    }
    pub(crate) fn compare(&self, other: &Dump, a: &Value) -> Result<Value> {
        self.snapshot(false)?
            .compare(other.snapshot(false)?.as_ref(), a)
    }
    fn refresh(&self, a: &Value) -> Result<Value> {
        let mut status = self.2.lock().map_err(|_| "Ошибка задачи")?;
        match a["mode"].as_str() {
            Some("start") if *status != "running" => {
                *status = "running".into();
                let dump = self.clone();
                if std::thread::Builder::new()
                    .spawn(move || {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            dump.snapshot(true)
                        }));
                        *dump.2.lock().unwrap() = match result {
                            Ok(Ok(_)) => "done".into(),
                            Ok(Err(e)) => e,
                            Err(_) => "failed".into(),
                        };
                    })
                    .is_err()
                {
                    *status = "failed".into()
                }
            }
            Some("start" | "status") => {}
            _ => return Err("Укажите mode start или status".into()),
        }
        Ok(json!({"state":if status.is_empty(){"idle"}else{status.as_str()}}))
    }
    pub fn export_docs(&self, out: &Path) -> Result<usize> {
        self.snapshot(false)?.export(out)
    }
    pub(crate) fn call(&self, name: &str, a: &Value) -> Result<Value> {
        if matches!(name, "diagnostic_report" | "test_report") {
            return self.6.read(name, a);
        }
        if name == "index_refresh" {
            return self.refresh(a);
        }
        let index = self.snapshot(name == "reload_dump")?;
        if insights::local(name) {
            return index.call(name, a);
        }
        if matches!(
            name,
            "validate_query_offline"
                | "method_calls"
                | "index_status"
                | "find_object"
                | "read_module"
                | "object_dossier"
                | "role_rights"
                | "object_markdown"
        ) {
            return index.call(name, a);
        }
        let xmls = &index.xml;
        let layout = &index.layout;
        if name == "list_extensions" {
            return Ok(json!(layout.entries));
        }
        let root = layout.select(&self.0, a)?;
        if name == "search_code" && a["mode"] == "fts" {
            let cache = index
                .disk
                .as_ref()
                .ok_or("Для fts задайте MCP_1C_INDEX_DIR")?;
            let hits = cache.search(a, |path| {
                let p = self.0.join(path);
                let Some((dir, scope)) = layout.owner(&p) else {
                    return false;
                };
                index.has_module(path)
                    && (dir == self.0 || scope.is_some())
                    && a["extension"].as_str().is_none_or(|k| Some(k) == scope)
                    && match a["namespace"].as_str() {
                        Some("ext") => scope.is_some(),
                        Some("base") => scope.is_none(),
                        _ => true,
                    }
            })?;
            return Ok(layout.annotate(&self.0, hits));
        }
        if name == "search_code" {
            return Ok(layout.annotate(&self.0, self.search(a, layout, &index.bsl)?));
        }
        if root.join("Configuration/Configuration.mdo").is_file()
            && !root.join("Configuration.xml").is_file()
        {
            return index.edt(name, a);
        }
        if !root.join("Configuration.xml").is_file()
            && root == self.0
            && matches!(name, "get_configuration_info" | "reload_dump")
        {
            return Ok(json!({"name":"Контейнер расширений","extensions":layout.entries}));
        }
        let data = if root != self.0 && !root.join("Configuration.xml").is_file() {
            String::from(
                "<MetaDataObject><Configuration><Properties/></Configuration></MetaDataObject>",
            )
        } else {
            self.config(root)?
        };
        let doc = parse(&data)?;
        let conf = info(&doc)?;
        if matches!(name, "get_configuration_info" | "reload_dump") {
            return Ok(conf);
        }
        let mut tree = json!({});
        let mut all = vec![];
        for n in doc.descendants().filter(|n| {
            n.is_element() && n.parent().is_some_and(|p| p.has_tag_name("ChildObjects"))
        }) {
            let k = n.tag_name().name();
            if let Some(s) = n.text() {
                tree.as_object_mut()
                    .unwrap()
                    .entry(k)
                    .or_insert(json!([]))
                    .as_array_mut()
                    .unwrap()
                    .push(json!(s));
                all.push(format!("{k}.{s}"))
            }
        }
        if name == "get_metadata_tree" {
            return Ok(tree);
        }
        let target = if name == "metadata_summary" {
            let kind = match a["kind"].as_str().unwrap_or("configuration") {
                "configuration" => {
                    return Ok(json!({"configuration":conf,"object_counts":super::tree(tree,"")?}));
                }
                "object" => a["object_type"].as_str().ok_or("Укажите object_type")?,
                "subsystem" => "Subsystem",
                _ => return Err("Проверьте kind".into()),
            };
            format!("{kind}.{}", a["name"].as_str().ok_or("Укажите name")?)
        } else {
            format!(
                "{}.{}",
                a["object_type"].as_str().unwrap_or_default(),
                a["object_name"].as_str().unwrap_or_default()
            )
        };
        let mut result = vec![];
        for path in xmls {
            if layout.owner(path).is_none_or(|(dir, _)| dir != root) {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            match name {
                "get_form_structure" => {
                    let (kind, obj) = target.split_once('.').ok_or("Нужен вид объекта")?;
                    let parts: Vec<_> = rel.split('/').collect();
                    let form = match parts.as_slice() {
                        [folder, id, "Forms", form, "Ext", "Form.xml"]
                            if metadata::kind(folder) == kind && *id == obj =>
                        {
                            *form
                        }
                        ["CommonForms", id, "Ext", "Form.xml"]
                            if kind == "CommonForm" && *id == obj =>
                        {
                            *id
                        }
                        _ => continue,
                    };
                    if a["form_name"].as_str().is_some_and(|s| s != form) {
                        continue;
                    }
                    let xml = read(path)?;
                    let mut detail = forms::describe(&parse(&xml)?, form)?;
                    detail["path"] = json!(rel);
                    detail["extension"] = a["extension"].clone();
                    result.push(detail);
                    continue;
                }
                "find_event_subscriptions" if !rel.starts_with("EventSubscriptions/") => continue,
                "analyze_subsystems" if !rel.starts_with("Subsystems/") => continue,
                "metadata_summary" | "get_object_structure"
                    if target.rsplit('.').next() != Some(stem.as_ref()) =>
                {
                    continue;
                }
                _ => {}
            }
            let xml = read(path)?;
            let d = parse(&xml)?;
            let Some(obj) = d.root_element().children().find(Node::is_element) else {
                continue;
            };
            let Some(p) = obj.children().find(|n| n.has_tag_name("Properties")) else {
                continue;
            };
            let id = field(p, "Name");
            let kind = obj.tag_name().name();
            let qualified = if kind == "Subsystem" {
                rel.trim_end_matches(".xml")
                    .replace("Subsystems/", "")
                    .replace('/', ".")
            } else {
                id.to_owned()
            };
            if name == "find_event_subscriptions" && kind == "EventSubscription" {
                if p.descendants().filter(|n| n.is_text()).any(|n| {
                    let s = n
                        .text()
                        .unwrap_or_default()
                        .replace("Ref.", ".")
                        .replace("Object.", ".");
                    let value = s.trim().rsplit(':').next().unwrap_or_default();
                    value.split_once('.').is_some_and(|(kind, id)| {
                        a["name"] == id && a["object_type"].as_str().is_none_or(|t| t == kind)
                    })
                }) {
                    result.push(
                        json!({"name":id,"event":field(p,"Event"),"handler":field(p,"Handler")}),
                    )
                }
            } else if name == "analyze_subsystems" && kind == "Subsystem" {
                let content: Vec<_> = p
                    .descendants()
                    .filter(|n| {
                        n.has_tag_name("Item") && n.ancestors().any(|a| a.has_tag_name("Content"))
                    })
                    .filter_map(|n| n.text())
                    .collect();
                result.push(json!({"fullName":rel.trim_end_matches(".xml").replace("Subsystems/","").replace('/',"."),"content":content}))
            } else if matches!(name, "metadata_summary" | "get_object_structure")
                && (format!("{kind}.{qualified}") == target || format!("{kind}.{id}") == target)
            {
                let fields:Vec<_>=obj.descendants().filter(|n|n.has_tag_name("Properties")&&*n!=p).map(|n|{
                    let owner=n.parent_element().unwrap();
                    let parent=owner.ancestors().skip(1).find_map(|ancestor|ancestor.children().find(|c|c.has_tag_name("Properties")).map(|c|field(c,"Name")));
                    let mut qualifiers=json!({});
                    for t in n.children().filter(|c|c.has_tag_name("Type")).flat_map(|t|t.children()).filter(|c|c.tag_name().name().ends_with("Qualifiers")){
                        qualifiers[t.tag_name().name()]=forms::props(t)
                    }
                    json!({"kind":owner.tag_name().name(),"name":field(n,"Name"),"types":forms::types(n),"parent":parent,"properties":forms::props(n),"qualifiers":qualifiers})
                }).collect();
                let content: Vec<_> = p
                    .descendants()
                    .filter(|n| {
                        n.has_tag_name("Item") && n.ancestors().any(|a| a.has_tag_name("Content"))
                    })
                    .filter_map(|n| n.text())
                    .collect();
                let mut summary =
                    json!({"name":id,"object":target,"fields":fields,"content":content});
                for (tag, key) in [
                    ("Attribute", "attributes"),
                    ("TabularSection", "tabularParts"),
                    ("Dimension", "dimensions"),
                    ("Resource", "resources"),
                    ("EnumValue", "values"),
                    ("AddressingAttribute", "addressing_attributes"),
                    ("AccountingFlag", "accounting_flags"),
                    (
                        "ExtDimensionAccountingFlag",
                        "ext_dimension_accounting_flags",
                    ),
                    ("Column", "columns"),
                ] {
                    summary[key] = Value::Array(
                        fields
                            .iter()
                            .filter(|v| v["kind"] == tag)
                            .cloned()
                            .collect(),
                    );
                }
                for (tag, key) in [
                    ("Form", "forms"),
                    ("Template", "templates"),
                    ("Command", "commands"),
                ] {
                    summary[key] = json!(
                        obj.descendants()
                            .filter(|n| n.has_tag_name(tag))
                            .filter_map(|n| n.text())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                    )
                }
                if name == "metadata_summary" {
                    details::extend(&mut summary, p, &self.0, path, &xml, a)
                }
                summary["extension"] = a["extension"].clone();
                summary["path"] = json!(rel);
                summary["object_properties"] = forms::props(p);
                for part in summary["tabularParts"].as_array_mut().unwrap() {
                    part["attributes"] = json!(
                        fields
                            .iter()
                            .filter(|f| f["kind"] == "Attribute" && f["parent"] == part["name"])
                            .collect::<Vec<_>>()
                    )
                }
                summary["attributes"] = json!(
                    fields
                        .iter()
                        .filter(|f| f["kind"] == "Attribute" && f["parent"] == id)
                        .collect::<Vec<_>>()
                );
                return Ok(summary);
            }
        }
        match name {
            "analyze_subsystems" => Ok(json!({"subsystems":result,"allObjects":all})),
            "find_event_subscriptions" => Ok(json!(result)),
            "get_form_structure" if !result.is_empty() => Ok(json!(result)),
            _ => Err("Объект не найден в выгрузке".into()),
        }
    }
    fn search(&self, a: &Value, layout: &extensions::Layout, paths: &[PathBuf]) -> Result<Value> {
        let q = a["query"].as_str().unwrap_or_default();
        let mode = a["mode"].as_str().unwrap_or("smart");
        let limit = a["limit"].as_u64().unwrap_or(50);
        if limit > 500 {
            return Err("Не более 500 совпадений".into());
        }
        let mut ranker = if matches!(mode, "smart" | "all_of") {
            if a.get("offset").is_some() || a.get("path").is_some() {
                return Err("Путь и смещение доступны в exact и regex".into());
            }
            Some(search::Ranker::new(a, mode == "all_of")?)
        } else {
            None
        };
        let re = if ranker.is_none() {
            if q.is_empty() || q.len() > 4096 {
                return Err("Проверьте длину запроса".into());
            }
            let pattern = match mode {
                "regex" => q.to_owned(),
                "exact" => regex::escape(q),
                _ => return Err("Неизвестный режим поиска".into()),
            };
            Some(
                regex::RegexBuilder::new(&pattern)
                    .case_insensitive(true)
                    .build()
                    .map_err(|_| "Ошибка регулярного выражения")?,
            )
        } else {
            None
        };
        let mut skip = a["offset"].as_u64().unwrap_or_default();
        let mut hits = vec![];
        for path in paths {
            let rel = path
                .strip_prefix(&self.0)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let Some((dir, extension)) = layout.owner(path) else {
                continue;
            };
            if dir != self.0 && extension.is_none() {
                continue;
            }
            if a["extension"]
                .as_str()
                .is_some_and(|id| Some(id) != extension)
            {
                continue;
            }
            if a["namespace"].as_str().is_some_and(|ns| match ns {
                "ext" => extension.is_none(),
                "base" => extension.is_some(),
                _ => true,
            }) {
                continue;
            }
            if !search::selected(&rel, a) {
                continue;
            }
            let data = read(path)?;
            if let Some(rank) = &mut ranker {
                rank.scan(&rel, &data);
                continue;
            }
            for (i, line) in data.lines().enumerate() {
                if !re.as_ref().unwrap().is_match(line) {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                hits.push(json!({"path":rel,"line":i+1,"text":line.chars().take(1000).collect::<String>()}));
                if hits.len() as u64 >= limit {
                    return Ok(json!(hits));
                }
            }
        }
        Ok(if let Some(rank) = ranker {
            rank.results(limit as usize)
        } else {
            json!(hits)
        })
    }
}
