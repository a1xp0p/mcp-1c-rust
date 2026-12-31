use super::*;
use insights::page as paginate;
impl Index {
    pub(crate) fn edt(&self, name: &str, a: &Value) -> Result<Value> {
        match name {
            "get_metadata_tree" => {
                let mut map: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
                for v in &self.objects {
                    map.entry(s(&v["kind"])).or_default().push(&v["name"])
                }
                Ok(json!(map))
            }
            "reload_dump" | "get_configuration_info" => self
                .objects
                .iter()
                .find(|o| o["kind"] == "Configuration")
                .cloned()
                .ok_or("Нет Configuration.mdo".into()),
            "get_object_structure" => self
                .object(
                    "",
                    &format!("{}.{}", s(&a["object_type"]), s(&a["object_name"])),
                )
                .cloned(),
            _ => Err("Операция пока не поддерживает EDT".into()),
        }
    }
    fn object(&self, scope: &str, q: &str) -> Result<&Value> {
        let hits = self
            .lookup
            .get(&(scope.to_owned(), key(q)))
            .ok_or_else(|| format!("Объект не найден: {q}"))?;
        if let [i] = hits[..] {
            Ok(&self.objects[i])
        } else {
            Err("Укажите полное имя объекта".into())
        }
    }
    fn data_path(&self, a: &Value) -> Result<Value> {
        let scope = s(&a["extension"]);
        let start = s(&self
            .object(scope, s(&a["from"]))
            .map_err(|e| format!("from: {e}"))?["object"]);
        let end = s(&self
            .object(scope, s(&a["to"]))
            .map_err(|e| format!("to: {e}"))?["object"]);
        let mut parents = BTreeMap::from([(start, start)]);
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(node) = queue.pop_front() {
            if node == end {
                break;
            }
            let obj = self.object(scope, node)?;
            for r in obj["references"].as_array().into_iter().flatten() {
                if let Ok(next) = self.object(scope, s(r)) {
                    let id = s(&next["object"]);
                    if let std::collections::btree_map::Entry::Vacant(e) = parents.entry(id) {
                        e.insert(node);
                        queue.push_back(id)
                    }
                }
            }
        }
        let mut pos = end;
        let mut path = vec![];
        while let Some(prev) = parents.get(pos) {
            path.push(pos);
            if pos == start {
                break;
            }
            pos = prev
        }
        path.reverse();
        Ok(json!({"path":path,"direction":"outgoing","index_errors":self.errors.len()}))
    }
    fn owns(&self, p: &Path, scope: &str) -> bool {
        self.layout
            .owner(p)
            .is_some_and(|(dir, k)| (dir == self.root || k.is_some()) && k.unwrap_or("") == scope)
    }
    pub(crate) fn has_module(&self, path: &str) -> bool {
        self.modules.contains_key(path)
    }
    fn module(&self, path: &str, scope: &str) -> Result<&Path> {
        self.modules
            .get(path)
            .filter(|p| self.owns(p, scope))
            .map(PathBuf::as_path)
            .ok_or_else(|| format!("Модуль не найден в выбранной области: {path}"))
    }
    fn inventory(&self, scope: &str) -> Result<BTreeMap<String, Value>> {
        let mut out = BTreeMap::new();
        for o in &self.objects {
            if s(&o["extension"]) != scope {
                continue;
            }
            let mut v = o.clone();
            for k in ["extension", "path", "modules", "guid"] {
                v.as_object_mut().unwrap().remove(k);
            }
            out.insert(s(&o["object"]).to_owned(), v);
        }
        for (owner, role, part) in &self.rights {
            if owner == scope {
                out.insert(format!("Role.{role}.rights"), part.as_ref().clone());
            }
        }
        for ((owner, report), schemas) in &self.schemas {
            if owner == scope {
                let mut items = schemas.clone();
                for item in &mut items {
                    item.as_object_mut().unwrap().remove("path");
                }
                out.insert(format!("Report.{report}.schemas"), json!(items));
            }
        }
        for p in self.modules.values().filter(|p| self.owns(p, scope)) {
            let (dir, _) = self.layout.owner(p).unwrap();
            out.insert(rel(dir, p), json!(Sha256::digest(read(p)?).to_vec()));
        }
        Ok(out)
    }
    pub(crate) fn compare(&self, other: &Self, a: &Value) -> Result<Value> {
        let scope = s(&a["extension"]);
        let right = if std::ptr::eq(self, other) {
            s(&a["other"])
        } else {
            scope
        };
        for (idx, id) in [(self, scope), (other, right)] {
            if !id.is_empty() && !idx.layout.entries.iter().any(|e| e["extension"] == id) {
                return Err("Нет расширения".into());
            }
        }
        let mut result = differences(self.inventory(scope)?, other.inventory(right)?, a)?;
        result["index_errors"] = json!([self.errors.len(), other.errors.len()]);
        Ok(result)
    }
    fn references(&self, a: &Value, impact: bool) -> Result<Value> {
        let scope = s(&a["extension"]);
        let mut result = json!({"index_errors":self.errors.len(),"confidence":"text_candidates"});
        let mut term = s(&a["query"]);
        if impact {
            let obj = self.object(scope, term)?;
            term = a["field"].as_str().unwrap_or(s(&obj["name"]));
            result["object"] = self.dossier(obj);
            let mut args = a.clone();
            args["query"] = obj["object"].clone();
            result["rights"] = self.call("role_rights", &args)?;
        }
        if term.trim().is_empty() || term.len() > 1024 {
            return Err("Проверьте имя".into());
        }
        let re = regex::RegexBuilder::new(&format!(r"\b{}\b", regex::escape(term)))
            .case_insensitive(true)
            .build()
            .map_err(|_| "Ошибка имени")?;
        let mut rows = vec![];
        let mut total = 0usize;
        let skip = a["offset"].as_u64().unwrap_or(0) as usize;
        let limit = a["limit"].as_u64().unwrap_or(50) as usize;
        let mut errors = 0;
        for p in self.modules.values().chain(&self.xml) {
            if !self.owns(p, scope)
                && !(impact
                    && scope.is_empty()
                    && self.layout.owner(p).is_some_and(|(_, k)| k.is_some()))
            {
                continue;
            }
            let Ok(data) = read(p) else {
                errors += 1;
                continue;
            };
            for (i, line) in data.lines().enumerate() {
                if let Some(m) = re.find(line) {
                    if total >= skip && rows.len() < limit {
                        let start = line.floor_char_boundary(m.start().saturating_sub(100));
                        rows.push(json!({"path":rel(&self.root,p),"line":i+1,"text":line[start..].chars().take(250).collect::<String>()}))
                    }
                    total += 1;
                }
            }
        }
        result["rows"] = json!(rows);
        result["total"] = json!(total);
        result["read_errors"] = json!(errors);
        Ok(result)
    }
    pub(super) fn workspace(&self, name: &str, a: &Value) -> Result<Value> {
        let scope = s(&a["extension"]);
        let path = s(&a["path"]);
        match name {
            "find_data_path" => return self.data_path(a),
            "find_references" | "impact_analysis" => {
                return self.references(a, name == "impact_analysis");
            }
            "compare_extensions" => return self.compare(self, a),
            "compare_metadata" => {
                let obj = |q: &str| -> Result<BTreeMap<String, Value>> {
                    Ok(self
                        .object(scope, q)?
                        .as_object()
                        .unwrap()
                        .clone()
                        .into_iter()
                        .collect())
                };
                return differences(obj(s(&a["query"]))?, obj(s(&a["other"]))?, a);
            }
            "get_form_handlers" => {
                let p = self
                    .xml
                    .iter()
                    .find(|p| {
                        p.ends_with("Form.xml") && rel(&self.root, p) == path && self.owns(p, scope)
                    })
                    .ok_or_else(|| format!("Нет Form.xml: {path}"))?;
                let data = read(p)?;
                let form = forms::describe(&parse(&data)?, path)?;
                let module = format!("{}/Module.bsl", path.trim_end_matches(".xml"));
                let mut events = form["events"].clone();
                if let Ok(p) = self.module(&module, scope) {
                    let text = read(p)?;
                    for e in events.as_array_mut().unwrap() {
                        e["definitions"] = json!(insights::module(
                            "go_to_definition",
                            &json!({"query":e["handler"]}),
                            &module,
                            &text
                        )?)
                    }
                }
                return Ok(json!({"events":events,"commands":form["commands"],"module":module}));
            }
            "compare_modules" => {
                return diff(
                    &read(self.module(path, scope)?)?,
                    &read(self.module(s(&a["other"]), scope)?)?,
                    a,
                );
            }
            "git_history" | "git_blame" | "review_changes" => {
                let data = read(self.module(path, scope)?)?;
                return git(name, &self.root, path, &data, a);
            }
            _ => {}
        }
        let mut rows = vec![];
        let mut total = 0;
        let mut errors = 0;
        let skip = a["offset"].as_u64().unwrap_or(0);
        let limit = a["limit"].as_u64().unwrap_or(50) as usize;
        if a.get("path").is_some() {
            self.module(path, scope)?;
        }
        for (id, p) in &self.modules {
            if !self.owns(p, scope) || !path.is_empty() && id != path {
                continue;
            }
            let data = match read(p) {
                Ok(v) => v,
                Err(e) if !path.is_empty() => return Err(e),
                Err(_) => {
                    errors += 1;
                    continue;
                }
            };
            for row in insights::module(name, a, id, &data)? {
                if total >= skip && rows.len() < limit {
                    rows.push(row)
                }
                total += 1;
            }
        }
        Ok(json!({"total":total,"offset":skip,"rows":rows,"read_errors":errors}))
    }
}
fn differences(x: BTreeMap<String, Value>, y: BTreeMap<String, Value>, a: &Value) -> Result<Value> {
    let keys: BTreeSet<_> = x.keys().chain(y.keys()).collect();
    Ok(paginate(keys.into_iter().filter(|k|x.get(*k)!=y.get(*k)).map(|k|json!({"key":k,"change":if !x.contains_key(k){"added"}else if !y.contains_key(k){"removed"}else{"changed"}})).collect(),a))
}
fn diff(left: &str, right: &str, a: &Value) -> Result<Value> {
    let diff = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_secs(2))
        .diff_lines(left, right);
    Ok(paginate(diff.iter_all_changes().filter(|c|c.tag()!=similar::ChangeTag::Equal).map(|c|json!({"change":c.tag().to_string(),"old":c.old_index().map(|n|n+1),"new":c.new_index().map(|n|n+1),"text":c.value()})).collect(),a))
}
fn git(name: &str, root: &Path, path: &str, data: &str, a: &Value) -> Result<Value> {
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(root).env("GIT_OPTIONAL_LOCKS", "0").args([
        "--no-pager",
        "--literal-pathspecs",
        "-c",
        "core.fsmonitor=false",
    ]);
    let n = a["limit"].as_u64().unwrap_or(30);
    let offset = a["offset"].as_u64().unwrap_or(0);
    let count = n + 1;
    match name {
        "git_history" => {
            cmd.args([
                "log",
                "--no-show-signature",
                "--format=%h %ad %an %s",
                "--date=short",
                &format!("-{count}"),
                &format!("--skip={offset}"),
                "--",
                path,
            ]);
        }
        "git_blame" => {
            let start = offset.saturating_add(1);
            cmd.args([
                "blame",
                "--no-textconv",
                "-L",
                &format!("{start},+{count}"),
                "HEAD",
                "--",
                path,
            ]);
        }
        _ => {
            cmd.args(["show", "--no-textconv", &format!("HEAD:./{path}")]);
        }
    }
    let out = cmd.output().map_err(|_| "Git недоступен")?;
    if !out.status.success() {
        return Err("Проверьте Git и наличие файла в HEAD".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if name == "review_changes" {
        return diff(&text, data, a);
    }
    let mut lines = text.lines();
    let page = lines.by_ref().take(n as usize).collect::<Vec<_>>();
    let more = lines.next().is_some();
    Ok(
        json!({"lines":page,"offset":offset,"has_more":more,"next_offset":more.then(||offset.saturating_add(n))}),
    )
}
