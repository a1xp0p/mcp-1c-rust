//! Локальный индекс одной выгрузки. При включённом SQLite сохраняем также граф и текст BSL.
use crate::{
    dump::{field, parse, read},
    extensions::Layout,
    *,
};
use roxmltree::Node;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
mod subscriptions;
mod workspace;
type Key = (String, String);
pub struct Index {
    root: PathBuf,
    pub disk: Option<cache::Cache>,
    pub elapsed: u128,
    definitions: std::sync::OnceLock<analysis::Definitions>,
    graph: std::sync::OnceLock<Result<analysis::Graph>>,
    pub layout: Layout,
    pub xml: Vec<PathBuf>,
    pub bsl: Vec<PathBuf>,
    cache: BTreeMap<PathBuf, ([u8; 32], Arc<Value>)>,
    objects: Vec<Value>,
    module_stamps: std::collections::HashMap<PathBuf, String>,
    object_stamps: BTreeMap<PathBuf, String>,
    lookup: BTreeMap<Key, Vec<usize>>,
    incoming: BTreeMap<Key, BTreeSet<String>>,
    modules: BTreeMap<String, PathBuf>,
    rights: Vec<(String, String, Arc<Value>)>,
    schemas: BTreeMap<Key, Vec<Value>>,
    errors: Vec<String>,
    reused: usize,
}
fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(tag))
}
fn synonym<'a>(n: Node<'a, '_>) -> &'a str {
    child(n, "Synonym")
        .and_then(|v| v.descendants().find(|c| c.has_tag_name("content")))
        .and_then(|c| c.text())
        .unwrap_or_default()
}
fn key(q: &str) -> String {
    let q = q.trim();
    if let Ok(id) = uuid::Uuid::parse_str(q) {
        return id.to_string();
    }
    if let Some((kind, name)) = q.split_once('.') {
        format!("{}.{name}", metadata::kind(kind)).to_lowercase()
    } else {
        q.to_lowercase()
    }
}
// Ссылки типов имеют вид cfg:CatalogRef.Товары, движения — AccumulationRegister.Остатки.
fn reference(t: &str) -> Option<String> {
    let (kind, id) = t.trim().rsplit(':').next()?.split_once('.')?;
    let kind = kind
        .strip_suffix("Ref")
        .or_else(|| kind.strip_suffix("Object"))
        .or_else(|| kind.strip_suffix("Manager"))
        .unwrap_or(kind);
    if !kind.starts_with(|c: char| c.is_ascii_uppercase())
        || !kind.chars().all(|c| c.is_ascii_alphabetic())
        || id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    {
        return None;
    }
    Some(format!("{kind}.{id}"))
}
fn extract(data: &str) -> Result<Value> {
    let doc = parse(data)?;
    let root = doc.root_element();
    if !field(root, "name").is_empty() && root.attribute("uuid").is_some() {
        let mut refs = BTreeSet::new();
        let mut fields = vec![];
        for node in root.descendants().filter(Node::is_element) {
            if let Some(r) = node.text().and_then(reference) {
                refs.insert(r);
            }
            if node != root && !field(node, "name").is_empty() {
                fields.push(json!({"name":field(node,"name"),"kind":node.tag_name().name(),"types":forms::types(node)}))
            }
        }
        return Ok(
            json!({"kind":root.tag_name().name(),"name":field(root,"name"),"guid":root.attribute("uuid"),"fields":fields,"references":refs,"movements":[],"children":[]}),
        );
    }
    if root.has_tag_name("Rights") {
        // Храним запреты и шаблоны. RLS не вычисляется от имени пользователя.
        let mut rows = vec![];
        let mut defaults = json!({});
        for n in root.children().filter(Node::is_element) {
            match n.tag_name().name() {
                "object" => {
                    for r in n.children().filter(|r| r.has_tag_name("right")) {
                        let rls: Vec<_> = r
                            .descendants()
                            .filter(|c| c.has_tag_name("restrictionByCondition"))
                            .map(|c| {
                                json!({
                                    "condition": field(c, "condition"),
                                    "standard": field(c,"standard"),
                                    "xml": &data[c.range()]
                                })
                            })
                            .collect();
                        rows.push(json!({
                            "object": field(n,"name"), "right": field(r,"name"),
                            "value": field(r,"value"), "rls": rls
                        }));
                    }
                }
                "restrictionTemplate" => rows.push(json!({
                    "template": field(n,"name"), "condition": field(n,"condition"),
                    "xml": &data[n.range()]
                })),
                tag => defaults[tag] = json!(n.text()),
            }
        }
        rows.push(json!({"defaults":defaults}));
        return Ok(json!({"rights":rows}));
    }
    if root.has_tag_name("DataCompositionSchema") {
        let mut sets = vec![];
        for ds in root.descendants().filter(|n| n.has_tag_name("dataSet")) {
            let fields: Vec<_> = ds
                .children()
                .filter(|n| n.has_tag_name("field"))
                .map(|n| json!({"path":field(n,"dataPath"),"field":field(n,"field")}))
                .collect();
            sets.push(json!({"name":field(ds,"name"),"query":field(ds,"query"),"fields":fields}));
        }
        let props:Vec<_>=root.children().filter(|n|matches!(n.tag_name().name(),"parameter"|"totalField"|"calculatedField"|"dataSetLink"|"settingsVariant")).map(|n|json!({"kind":n.tag_name().name(),"name":field(n,"name"),"path":field(n,"dataPath"),"expression":field(n,"expression"),"source":field(n,"sourceDataSet"),"destination":field(n,"destinationDataSet")})).collect();
        return Ok(json!({"datasets":sets,"settings":props}));
    }
    if !root.has_tag_name("MetaDataObject") {
        return Ok(Value::Null);
    }
    let Some(obj) = root.children().find(Node::is_element) else {
        return Ok(Value::Null);
    };
    let Some(p) = child(obj, "Properties") else {
        return Ok(Value::Null);
    };
    let mut refs = BTreeSet::new();
    let mut movements = BTreeSet::new();
    let mut fields = vec![];
    for n in obj.descendants() {
        if n.is_text()
            && let Some(r) = reference(n.text().unwrap_or_default())
        {
            if n.ancestors().any(|a| a.has_tag_name("RegisterRecords")) {
                movements.insert(r.clone());
            }
            refs.insert(r);
        }
        if n.has_tag_name("Properties")
            && n != p
            && let Some(owner) = n.parent_element()
        {
            let parent = owner
                .ancestors()
                .skip(1)
                .find_map(|a| child(a, "Properties").map(|v| field(v, "Name")));
            fields.push(json!({"name":field(n,"Name"),"kind":owner.tag_name().name(),"parent":parent,"types":forms::types(n),"synonym":synonym(n),"comment":field(n,"Comment")}));
        }
    }
    let children: Vec<_> = child(obj, "ChildObjects")
        .into_iter()
        .flat_map(|c| c.children())
        .filter(Node::is_element)
        .filter_map(|n| n.text().map(|t| (n.tag_name().name(), t.trim())))
        .filter(|(_, t)| !t.is_empty())
        .collect();
    let mut item = json!({"kind":obj.tag_name().name(),"name":field(p,"Name"),"guid":obj.attribute("uuid"),"synonym":synonym(p),"comment":field(p,"Comment"),"fields":fields,"children":children,"references":refs,"movements":movements,"handler":field(p,"Handler")});
    let tag = match obj.tag_name().name() {
        "EventSubscription" => {
            item["event"] = json!(field(p, "Event"));
            "Source"
        }
        "DefinedType" => "Type",
        _ => return Ok(item),
    };
    item["sources"] = json!(
        child(p, tag)
            .into_iter()
            .flat_map(|n| n.descendants())
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .map(|v| v
                .trim()
                .rsplit(':')
                .next()
                .unwrap_or_default()
                .to_lowercase())
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
    );
    Ok(item)
}
fn page(rows: Vec<Value>, a: &Value) -> Value {
    let offset = a["offset"].as_u64().unwrap_or(0) as usize;
    let limit = a["limit"].as_u64().unwrap_or(50) as usize;
    json!({"total":rows.len(),"offset":offset,"rows":rows.into_iter().skip(offset).take(limit).collect::<Vec<_>>()})
}
impl Index {
    pub fn build(
        root: &Path,
        inventory: dump::Inventory,
        old: Option<&Self>,
        dir: Option<&Path>,
        verify: bool,
    ) -> Result<Self> {
        let dump::Inventory { xml, bsl, stamps } = inventory;
        let mut disk = dir.map(|p| cache::Cache::open(root, p)).transpose()?;
        let layout = Layout::discover(root, &xml)?;
        let mut idx = Self {
            root: root.to_owned(),
            disk: None,
            elapsed: 0,
            definitions: Default::default(),
            graph: Default::default(),
            layout,
            xml,
            bsl,
            cache: BTreeMap::new(),
            objects: vec![],
            object_stamps: BTreeMap::new(),
            module_stamps: Default::default(),
            lookup: BTreeMap::new(),
            incoming: BTreeMap::new(),
            modules: BTreeMap::new(),
            rights: vec![],
            schemas: BTreeMap::new(),
            errors: vec![],
            reused: 0,
        };
        for path in &idx.bsl {
            if idx
                .layout
                .owner(path)
                .is_some_and(|(dir, k)| dir == root || k.is_some())
            {
                idx.modules.insert(rel(root, path), path.clone());
            }
        }
        for path in &idx.xml {
            let Some((dir, extension)) = idx.layout.owner(path) else {
                continue;
            };
            if dir != root && extension.is_none() {
                continue;
            }
            let scope = extension.unwrap_or_default().to_owned();
            let local = rel(dir, path);
            if local == "ConfigDumpInfo.xml"
                || local.contains("/Ext/")
                    && !local.ends_with("/Rights.xml")
                    && !(local.starts_with("Reports/") && local.ends_with("/Template.xml"))
            {
                continue;
            }
            let path_id = rel(root, path);
            let stamp = stamps.get(path).map(String::as_str);
            let (hash, part) = if !verify
                && let Some(c) = &mut disk
                && let Some((hash, v)) = c.unchanged::<Value>(&path_id, stamp)?
            {
                if v == "spreadsheet" {
                    continue;
                }
                c.fast_xml += 1;
                idx.reused += 1;
                (hash, Arc::new(v))
            } else {
                let data = match dump::read_index_file(
                    path,
                    local.starts_with("Reports/") && local.ends_with("/Ext/Template.xml"),
                ) {
                    Ok(Some(data)) => data,
                    Ok(None) => {
                        if let Some(c) = &disk {
                            c.save(&path_id, &[0; 32], stamp, &"spreadsheet", None)?;
                        }
                        continue;
                    }
                    Err(_) => {
                        idx.errors.push(rel(root, path));
                        continue;
                    }
                };

                let hash: [u8; 32] = Sha256::digest(data.as_bytes()).into();
                let part = if let Some(c) = &disk {
                    if let Some(v) = c.load::<Value>(&path_id, &hash, stamp)? {
                        idx.reused += 1;
                        Arc::new(v)
                    } else if let Ok(v) = extract(&data) {
                        c.save(&path_id, &hash, stamp, &v, None)?;
                        Arc::new(v)
                    } else {
                        idx.errors.push(path_id);
                        continue;
                    }
                } else if let Some((_, prior)) = old
                    .and_then(|i| i.cache.get(path))
                    .filter(|(h, _)| *h == hash)
                {
                    idx.reused += 1;
                    prior.clone()
                } else {
                    match extract(&data) {
                        Ok(v) => Arc::new(v),
                        Err(_) => {
                            idx.errors.push(rel(root, path));
                            continue;
                        }
                    }
                };
                (hash, part)
            };
            idx.cache.insert(path.clone(), (hash, part.clone()));
            if let Some(role) = local
                .strip_prefix("Roles/")
                .and_then(|v| v.strip_suffix("/Ext/Rights.xml"))
                && part["rights"].is_array()
            {
                idx.rights.push((scope, role.into(), part));
                continue;
            }
            let path_id = rel(root, path);
            if let Some(report) = local
                .strip_prefix("Reports/")
                .and_then(|v| v.split_once("/Templates/"))
                && part["datasets"].is_array()
            {
                let mut schema = (*part).clone();
                schema["path"] = json!(path_id);
                idx.schemas
                    .entry((scope, report.0.into()))
                    .or_default()
                    .push(schema);
                continue;
            }
            if s(&part["name"]).is_empty() {
                continue;
            }
            if let Some(mark) = stamp {
                idx.object_stamps.insert(path.clone(), mark.to_owned());
            }
            let mut item = (*part).clone();
            let mut id = format!("{}.{}", s(&item["kind"]), s(&item["name"]));
            let segments: Vec<_> = local.trim_end_matches(".xml").split('/').collect();
            if segments.len() > 2 && !local.ends_with(".mdo") {
                id = format!("{}.{}.{}", metadata::kind(segments[0]), segments[1], id);
                if item["kind"] == "Subsystem" {
                    id = format!(
                        "Subsystem.{}",
                        segments
                            .iter()
                            .skip(1)
                            .step_by(2)
                            .copied()
                            .collect::<Vec<_>>()
                            .join(".")
                    )
                }
            }
            let prefix = if local.ends_with(".mdo") {
                format!("{}/", path_id.rsplit_once('/').map_or("", |x| x.0))
            } else if item["kind"] == "Configuration" {
                rel(root, &dir.join("Ext")) + "/"
            } else {
                format!("{}/", path_id.trim_end_matches(".xml"))
            };
            let modules: Vec<_> = idx
                .modules
                .range(prefix.clone()..)
                .take_while(|(k, _)| k.starts_with(&prefix))
                .filter(|(_, p)| idx.layout.owner(p).is_some_and(|(d, _)| d == dir))
                .map(|(k, _)| k)
                .collect();
            item["modules"] = json!(modules);
            item["object"] = json!(id);
            item["path"] = json!(path_id);
            item["extension"] = json!(extension);
            for k in [
                id.as_str(),
                s(&item["name"]),
                s(&item["guid"]),
                s(&item["synonym"]),
            ] {
                if !k.is_empty() {
                    let hits = idx.lookup.entry((scope.clone(), key(k))).or_default();
                    if hits.last() != Some(&idx.objects.len()) {
                        hits.push(idx.objects.len())
                    }
                }
            }
            for r in item["references"].as_array().unwrap() {
                idx.incoming
                    .entry((scope.clone(), key(s(r))))
                    .or_default()
                    .insert(id.clone());
            }
            idx.objects.push(item);
        }
        if let Some(c) = &mut disk {
            for (path, p) in &idx.modules {
                let scope = idx.layout.owner(p).and_then(|(_, k)| k).unwrap_or_default();
                let mark = stamps.get(p).map(|v| format!("{v}:{scope}"));
                let stamp = mark.as_deref();
                if !verify && c.reuse_module(path, scope, stamp, None)? {
                    c.reused += 1;
                    c.fast_modules += 1;
                    continue;
                }
                let Ok(text) = read(p) else {
                    idx.errors.push(path.clone());
                    c.module_errors.push((path.clone(), scope.to_owned()));
                    continue;
                };
                let hash = Sha256::new()
                    .chain_update(scope)
                    .chain_update([0])
                    .chain_update(&text)
                    .finalize();
                if c.reuse_module(path, scope, stamp, Some(&hash))? {
                    c.reused += 1
                } else {
                    let mut g = analysis::Graph::default();
                    g.add(path, scope, Ok(text.clone()));
                    c.save_module(path, scope, stamp, &hash, &g, &text)?;
                }
            }
            c.finish()?;
            idx.disk = disk;
        }

        idx.module_stamps = stamps
            .into_iter()
            .filter(|(p, _)| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("bsl"))
            })
            .collect();
        Ok(idx)
    }

    pub fn object_file(&self, target: &str, scope: &str) -> Option<(&PathBuf, &[u8; 32])> {
        let ids = self.lookup.get(&(scope.to_owned(), key(target)))?;
        let mut hits = ids
            .iter()
            .map(|&id| &self.objects[id])
            .filter(|v| v["object"] == target);
        let path = self.root.join(hits.next()?["path"].as_str()?);
        if hits.next().is_some() {
            return None;
        }
        let path = &self.xml[self.xml.binary_search(&path).ok()?];
        if dump::stamp(&path.symlink_metadata().ok()?).as_ref()? != self.object_stamps.get(path)? {
            return None;
        }
        Some((path, &self.cache.get(path)?.0))
    }

    fn dossier(&self, item: &Value) -> Value {
        let mut v = item.clone();
        let id = key(s(&v["object"]));
        let scope = s(&v["extension"]).to_owned();
        v["incoming"] = json!(
            self.incoming
                .get(&(scope.clone(), id.clone()))
                .cloned()
                .unwrap_or_default()
        );
        let changes: Vec<_> = self
            .layout
            .entries
            .iter()
            .filter_map(|e| {
                let k = s(&e["extension"]);
                self.lookup
                    .contains_key(&(k.to_owned(), id.clone()))
                    .then_some(k)
            })
            .collect();
        v["extensions"] = json!(changes);
        if v["kind"] == "Report" {
            v["schemas"] = json!(
                self.schemas
                    .get(&(scope, s(&v["name"]).to_owned()))
                    .cloned()
                    .unwrap_or_default()
            )
        }
        v
    }
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let scope = s(&a["extension"]);
        if a.get("extension").is_some()
            && !self.layout.entries.iter().any(|e| e["extension"] == scope)
        {
            return Err("Нет расширения".into());
        }
        let q = key(s(&a["query"]));
        match name {
            "go_to_definition" if a.get("path").is_none() => {
                let mut page = if let Some(cache) = &self.disk {
                    cache.definitions(a, scope)?
                } else {
                    let defs = self.definitions.get_or_init(|| {
                        if let Some(Ok(graph)) = self.graph.get() {
                            return analysis::Definitions::from_graph(graph);
                        }
                        let mut defs = analysis::Definitions::default();
                        for (path, p) in &self.modules {
                            let scope = self
                                .layout
                                .owner(p)
                                .and_then(|(_, k)| k)
                                .unwrap_or_default();
                            defs.add(path, scope, read(p));
                        }
                        defs
                    });
                    defs.query(a, scope)
                };
                for row in page["rows"].as_array_mut().into_iter().flatten() {
                    let current = self.modules.get(s(&row["path"])).is_some_and(|p| {
                        p.symlink_metadata()
                            .ok()
                            .and_then(|m| dump::stamp(&m))
                            .is_some_and(|stamp| self.module_stamps.get(p) == Some(&stamp))
                    });
                    if !current {
                        row["stale"] = json!(true);
                    }
                }
                return Ok(page);
            }
            n if insights::local(n) && !matches!(n, "find_call_path" | "find_dead_code") => {
                return self.workspace(name, a);
            }
            "validate_query_offline" => {
                return queries::validate(a, |id| {
                    let hits = self.lookup.get(&(scope.to_owned(), key(id)))?;
                    hits.iter().find_map(|&i| {
                        (key(s(&self.objects[i]["object"])) == key(id))
                            .then(|| self.objects[i].clone())
                    })
                });
            }
            "method_calls" | "find_call_path" | "find_dead_code" => {
                return self
                    .graph
                    .get_or_init(|| {
                        if let Some(cache) = &self.disk {
                            return cache.graph();
                        }
                        let mut graph = analysis::Graph::default();
                        for (path, p) in &self.modules {
                            graph.add(
                                path,
                                self.layout
                                    .owner(p)
                                    .and_then(|(_, k)| k)
                                    .unwrap_or_default(),
                                read(p),
                            )
                        }
                        Ok(graph)
                    })
                    .as_ref()
                    .map_err(Clone::clone)?
                    .dispatch(name, a);
            }
            "index_status" => {
                return Ok(json!({
                     "persistent":self.disk.is_some(),
                     "graph_loaded":self.graph.get().is_some_and(Result::is_ok),
                     "sqlite_bytes":self.disk.as_ref().and_then(cache::Cache::bytes),
                     "elapsed_ms":self.elapsed,
                     "objects":self.objects.len(),
                     "modules":self.modules.len(),
                     "parsed_files":self.cache.len(),
                     "unchanged_xml":self.disk.as_ref().map(|c|c.fast_xml),
                     "unchanged_modules":self.disk.as_ref().map(|c|c.fast_modules),
                     "reused":self.reused,
                     "reused_modules":self.disk.as_ref().map(|c|c.reused),
                     "errors":page(self.errors.iter().map(|t|json!(t)).collect(),a)
                }));
            }
            "read_module" => {
                let path = self
                    .modules
                    .get(s(&a["path"]))
                    .ok_or_else(|| format!("Нет такого модуля в индексе: {}", s(&a["path"])))?;
                if self.layout.owner(path).and_then(|(_, k)| k) != a["extension"].as_str() {
                    return Err("Уточните extension модуля".into());
                }
                let raw = read(path)?;
                let data = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
                // Путь исходного модуля берём только из той же выгрузки.
                let base_path = self
                    .layout
                    .owner(path)
                    .and_then(|(dir, k)| k.map(|_| rel(dir, path)))
                    .filter(|name| {
                        self.modules
                            .get(name)
                            .and_then(|p| self.layout.owner(p))
                            .is_some_and(|(_, key)| key.is_none())
                    });

                let offset = a["offset"].as_u64().unwrap_or(0) as usize;
                let limit = a["limit"].as_u64().unwrap_or(200) as usize;
                // Для навигации показываем директивы перехвата на запрошенной странице BSL.
                let mut hooks = vec![];
                if !scope.is_empty() {
                    static HOOK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(
                        || {
                            regex::Regex::new(r#"(?i)^\s*&\s*(Перед|После|Вместо|ИзменениеИКонтроль|Before|After|Around|ChangeAndValidate)\s*\(\s*"([^"]+)""#).unwrap()
                        },
                    );
                    for (n, line) in data.lines().enumerate().skip(offset).take(limit) {
                        if let Some(c) = HOOK.captures(line) {
                            hooks.push(json!({"line":n+1,"annotation":&c[1],"method":&c[2]}));
                        }
                    }
                }
                return Ok(
                    json!({"path":a["path"],"extension":a["extension"],"base_path":base_path,"hooks":hooks,"offset":offset,"total":data.lines().count(),"text":data.lines().skip(offset).take(limit).collect::<Vec<_>>().join("\n")}),
                );
            }
            "role_rights" => {
                // Выбираем только запрошенную страницу. В крупных ролях бывают десятки тысяч прав.
                let offset = a["offset"].as_u64().unwrap_or(0) as usize;
                let limit = a["limit"].as_u64().unwrap_or(50) as usize;
                let mut total = 0;
                let mut rows = vec![];
                let mut defaults = json!({});
                for (owner, role, part) in &self.rights {
                    if owner != scope
                        || a["role"]
                            .as_str()
                            .is_some_and(|r| r.to_lowercase() != role.to_lowercase())
                    {
                        continue;
                    }
                    for row in part["rights"].as_array().unwrap() {
                        if let Some(d) = row.get("defaults") {
                            defaults[role] = d.clone();
                        }
                        if !q.is_empty() {
                            let obj = key(s(&row["object"]));
                            if obj != q && !obj.starts_with(&(q.clone() + ".")) {
                                continue;
                            }
                        }
                        total += 1;
                        if total <= offset || rows.len() >= limit {
                            continue;
                        }
                        let mut v = row.clone();
                        v["role"] = json!(role);
                        rows.push(v);
                    }
                }
                return Ok(
                    json!({"offset":offset,"total":total,"rows":rows,"defaults_by_role":defaults,"has_explicit_entries":if q.is_empty(){Value::Null}else{json!(total>0)},"effective_access":"not_evaluated"}),
                );
            }
            _ => {}
        }
        let hits = self
            .lookup
            .get(&(scope.to_owned(), q))
            .ok_or_else(|| format!("Объект не найден в выбранной выгрузке: {}", s(&a["query"])))?;
        if name == "find_object" {
            return Ok(page(
                hits.iter().map(|&i| self.objects[i].clone()).collect(),
                a,
            ));
        }
        if hits.len() != 1 {
            return Err("Несколько объектов. Укажите полное имя или GUID".into());
        }
        let item = self.dossier(&self.objects[hits[0]]);
        if name == "object_markdown" {
            return Ok(json!({"markdown":markdown(&item)}));
        }
        metadata::section(item, a)
    }
    // Каталог выбирает оператор при запуске CLI. Модель не задаёт путь и не может затереть существующий файл.
    pub fn export(&self, out: &Path) -> Result<usize> {
        fs::create_dir(out)
            .map_err(|_| "Нужен новый каталог документации с существующим родителем")?;
        let mut toc = String::from("# Конфигурация 1С\n\n");
        if !self.errors.is_empty() {
            toc += &format!(
                "Пропущено файлов с ошибками — {}. Подробности в index_status.\n\n",
                self.errors.len()
            );
        }
        for (i, v) in self.objects.iter().enumerate() {
            let file = format!("object-{:06}.md", i + 1);
            toc += &format!(
                "- [{}{}]({file})\n",
                escape(s(&v["object"])),
                v["extension"]
                    .as_str()
                    .map(|e| format!(" ({})", escape(e)))
                    .unwrap_or_default()
            );
            let mut body = markdown(&self.dossier(v));
            body += "\n[К оглавлению](README.md)\n";
            for target in v["references"].as_array().unwrap() {
                if let Some(hits) = self
                    .lookup
                    .get(&(s(&v["extension"]).to_owned(), key(s(target))))
                    && let [n] = hits.as_slice()
                {
                    body += &format!("\n[{}](object-{:06}.md)\n", escape(s(target)), n + 1);
                }
            }
            write_new(&out.join(file), &body)?;
        }
        write_new(&out.join("README.md"), &toc)?;
        Ok(self.objects.len())
    }
}
fn write_new(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    fs::File::create_new(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|_| "Ошибка записи документации. Проверьте неполный каталог".into())
}
fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace(['\r', '\n'], " ")
        .replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace('[', "\\[")
        .replace(']', "\\]")
}
fn markdown(v: &Value) -> String {
    let mut text = format!(
        "# {}\n\n{}\n\n{}\n\nGUID {}\n\n",
        escape(s(&v["object"])),
        escape(s(&v["synonym"])),
        escape(s(&v["comment"])),
        escape(s(&v["guid"]))
    );
    text += "## Реквизиты и табличные части\n\n| Вид | Владелец | Имя | Типы | Описание |\n|---|---|---|---|---|\n";
    for f in v["fields"].as_array().unwrap() {
        let types = f["types"]
            .as_array()
            .unwrap()
            .iter()
            .map(s)
            .collect::<Vec<_>>()
            .join(", ");
        text += &format!(
            "| {} | {} | {} | {} | {} {} |\n",
            escape(s(&f["kind"])),
            escape(s(&f["parent"])),
            escape(s(&f["name"])),
            escape(&types),
            escape(s(&f["synonym"])),
            escape(s(&f["comment"]))
        );
    }
    for (k, title) in [
        ("references", "Ссылки"),
        ("incoming", "Обратные ссылки"),
        ("movements", "Регистры движений"),
        ("modules", "Модули"),
        ("extensions", "Расширения"),
    ] {
        if let Some(rows) = v[k].as_array()
            && !rows.is_empty()
        {
            text += &format!("\n## {title}\n\n");
            for row in rows {
                text += &format!("- {}\n", escape(s(row)))
            }
        }
    }
    text
}
