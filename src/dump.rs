//! Снимок списка файлов разделяют все инструменты одной базы.
use super::*;
use crate::index::Index;
use roxmltree::{Document, Node};
use std::sync::{Arc, Mutex};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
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
    read_index_file(path, false)?.ok_or_else(|| "Нет содержимого".into())
}
pub(crate) fn read_index_file(path: &Path, report_template: bool) -> Result<Option<String>> {
    if !path.canonicalize().is_ok_and(|p| p == path) {
        return Err("Путь изменён после индексации".into());
    }
    let mut reader = BufReader::new(fs::File::open(path).map_err(|_| "Файл выгрузки недоступен")?);
    if report_template {
        // Табличные документы бывают больше 80 МиБ. Для индекса нужны только схемы СКД.
        static SHEET: std::sync::LazyLock<regex::bytes::Regex> = std::sync::LazyLock::new(|| {
            regex::bytes::Regex::new(r#"^\s*(?:<\?xml[^>]*\?>\s*)?<document\s+xmlns="http://v8\.1c\.ru/8\.2/data/spreadsheet""#).unwrap()
        });
        let header = reader.fill_buf().map_err(|_| "Ошибка чтения шаблона")?;
        if SHEET.is_match(header.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(header)) {
            return Ok(None);
        }
    }
    let mut s = String::new();
    reader
        .take(16 * 1024 * 1024 + 1)
        .read_to_string(&mut s)
        .map_err(|_| "Ожидался файл UTF-8")?;
    if s.len() > 16 * 1024 * 1024 {
        return Err("Файл выгрузки больше 16 МиБ".into());
    }
    Ok(Some(s))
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
#[derive(Default)]
pub(crate) struct Inventory {
    pub xml: Vec<PathBuf>,
    pub bsl: Vec<PathBuf>,
    pub stamps: std::collections::HashMap<PathBuf, String>,
}

pub(crate) fn stamp(meta: &fs::Metadata) -> Option<String> {
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(format!(
            "{}:{modified}:{}:{}:{}",
            meta.len(),
            meta.ino(),
            meta.ctime(),
            meta.ctime_nsec()
        ))
    }
    #[cfg(not(unix))]
    {
        let created = meta
            .created()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        Some(format!("{}:{modified}:{created}", meta.len()))
    }
}

fn files(root: &Path, persistent: bool) -> Result<Inventory> {
    let mut stamps = std::collections::HashMap::new();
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
            #[cfg(windows)]
            let metadata = e.metadata().map_err(|_| "Ошибка файла")?;
            // DirEntry на Windows уже содержит атрибуты. read повторно проверяет путь.
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            #[cfg(not(windows))]
            if !path.canonicalize().is_ok_and(|p| p == path) {
                continue;
            }
            if t.is_dir() {
                stack.push(path)
            } else if t.is_file()
                && let Some(ext) = path.extension()
            {
                if ext.eq_ignore_ascii_case("xml") || ext.eq_ignore_ascii_case("mdo") {
                    xml.push(path.clone())
                } else if ext.eq_ignore_ascii_case("bsl") {
                    bsl.push(path.clone())
                } else {
                    continue;
                }
                if persistent || ext.eq_ignore_ascii_case("bsl") {
                    #[cfg(not(windows))]
                    let metadata = e.metadata().map_err(|_| "Ошибка файла")?;
                    if let Some(value) = stamp(&metadata) {
                        stamps.insert(path, value);
                    }
                }
            }
        }
    }
    xml.sort();
    bsl.sort();
    Ok(Inventory { xml, bsl, stamps })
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
    fn config(&self, root: &Path) -> Result<(String, Value)> {
        let config = root
            .join("Configuration.xml")
            .canonicalize()
            .map_err(|_| "Нет Configuration.xml")?;
        if !config.starts_with(&self.0) {
            return Err("Ссылка за пределы выгрузки".into());
        }
        let data = read(&config)?;
        let details = info(&parse(&data)?)?;
        Ok((data, details))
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
            let start = std::time::Instant::now();
            let inventory = files(&self.0, self.5.is_some())?;
            if self.0.join("Configuration.xml").is_file() {
                self.config(&self.0)?;
            }
            let mut next = Index::build(
                &self.0,
                inventory,
                guard.as_deref(),
                self.5.as_deref(),
                reload,
            )?;
            next.elapsed = start.elapsed().as_millis();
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
        // Для паспорта основной конфигурации достаточно одного манифеста.
        if name == "get_configuration_info"
            && a.get("extension").is_none()
            && self.0.join("Configuration.xml").is_file()
        {
            return Ok(self.config(&self.0)?.1);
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
        if name == "search_code" {
            let limit = a["limit"].as_u64().unwrap_or(50) as usize;
            let hits = if a["mode"] == "fts" {
                let cache = index
                    .disk
                    .as_ref()
                    .ok_or("Для fts задайте MCP_1C_INDEX_DIR")?;
                cache.search(a, |path| {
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
                })?
            } else {
                self.search(a, layout, &index.bsl)?
            };
            let mut rows = layout.annotate(&self.0, hits);
            let items = rows.as_array_mut().unwrap();
            let more = items.len() > limit;
            items.truncate(limit);
            let offset = a["offset"].as_u64().unwrap_or(0);
            return Ok(
                json!({"rows":rows,"offset":offset,"has_more":more,"next_offset":more.then(||offset+limit as u64)}),
            );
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
        if name == "find_event_subscriptions" {
            return index.subscriptions(a);
        }
        let mut all = vec![];
        if !matches!(name, "metadata_summary" | "get_object_structure")
            || (name == "metadata_summary"
                && a["kind"].as_str().unwrap_or("configuration") == "configuration")
        {
            let data = if root != self.0 && !root.join("Configuration.xml").is_file() {
                String::from(
                    "<MetaDataObject><Configuration><Properties/></Configuration></MetaDataObject>",
                )
            } else {
                self.config(root)?.0
            };
            let doc = parse(&data)?;
            let conf = info(&doc)?;
            if matches!(name, "get_configuration_info" | "reload_dump") {
                return Ok(conf);
            }
            let mut tree = json!({});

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
            if name == "metadata_summary" {
                return Ok(json!({"configuration":conf,"object_counts":super::tree(tree,"")?}));
            }
            if name == "get_metadata_tree" {
                return Ok(tree);
            }
        }
        let target = if name == "metadata_summary" {
            let kind = match a["kind"].as_str().unwrap_or("configuration") {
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

        let indexed = if matches!(name, "metadata_summary" | "get_object_structure")
            && !target.starts_with("Subsystem.")
        {
            index
                .object_file(&target, a["extension"].as_str().unwrap_or_default())
                .filter(|(path, _)| {
                    layout.owner(path).is_some_and(|(dir, _)| dir == root)
                        && path.file_stem()
                            == Some(std::ffi::OsStr::new(
                                target.rsplit('.').next().unwrap_or_default(),
                            ))
                })
        } else {
            None
        };
        let xmls = indexed.map_or(xmls.as_slice(), |(path, _)| std::slice::from_ref(path));
        let cached = indexed
            .filter(|_| {
                matches!(
                    a["section"].as_str(),
                    Some("attributes" | "tabularParts" | "values")
                )
            })
            .and_then(|(path, hash)| {
                Some((
                    index.disk.as_ref()?,
                    path.strip_prefix(&self.0)
                        .ok()?
                        .to_string_lossy()
                        .replace('\\', "/"),
                    hash,
                ))
            });
        if let Some((db, path, hash)) = &cached
            && a.get("subsystem_content_offset").is_none()
            && a.get("subsystem_content_limit").is_none()
            && let Some(section) = a["section"].as_str()
            && let Some(rows) = db.section(path, hash, section)
        {
            let mut result = json!({"object":target,"extension":a["extension"],"path":xmls[0].strip_prefix(root).unwrap().to_string_lossy().replace('\\',"/")});
            if name == "metadata_summary" {
                result["sha256"] =
                    json!(hash.iter().map(|b| format!("{b:02x}")).collect::<String>());
            }
            result[section] = rows;
            return Ok(result);
        }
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
            if name == "analyze_subsystems" && kind == "Subsystem" {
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
                        obj.children()
                            .filter(|n| n.has_tag_name("ChildObjects"))
                            .flat_map(|n| n.children())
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
                summary["types"] = json!(forms::types(p));
                summary["based_on"] = json!(
                    p.children()
                        .filter(|n| n.has_tag_name("BasedOn"))
                        .flat_map(|n| n.descendants())
                        .filter(|n| n.is_text())
                        .filter_map(|n| n.text())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                );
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
                if let Some((db, key, hash)) = &cached {
                    use sha2::{Digest, Sha256};
                    if Sha256::digest(xml.as_bytes()).as_slice() == *hash {
                        db.save_sections(key, hash, &summary);
                    }
                }
                return Ok(summary);
            }
        }
        match name {
            "analyze_subsystems" => Ok(json!({"subsystems":result,"allObjects":all})),
            "get_form_structure" if !result.is_empty() => Ok(json!(result)),
            "get_form_structure" if a["form_name"].is_string() => Err(format!(
                "Форма не найдена: {target}.{}",
                a["form_name"].as_str().unwrap()
            )),
            _ => Err(format!("Объект не найден в выгрузке: {target}")),
        }
    }
    fn search(&self, a: &Value, layout: &extensions::Layout, paths: &[PathBuf]) -> Result<Value> {
        let q = a["query"].as_str().unwrap_or_default();
        let mode = a["mode"].as_str().unwrap_or("smart");
        let limit = a["limit"].as_u64().unwrap_or(50);
        if limit > 1000 {
            return Err("Не более 1000 совпадений".into());
        }
        let mut ranker = if matches!(mode, "smart" | "all_of") {
            if a.get("path").is_some() {
                return Err("Путь доступен в exact и regex".into());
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
            let raw = read(path)?;
            let data = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
            if let Some(rank) = &mut ranker {
                rank.scan(&rel, data);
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
                if hits.len() as u64 > limit {
                    return Ok(json!(hits));
                }
            }
        }
        Ok(if let Some(rank) = ranker {
            rank.results(skip as usize, limit as usize + 1)
        } else {
            json!(hits)
        })
    }
}
