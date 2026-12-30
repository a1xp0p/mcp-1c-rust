//! Лексический разбор BSL и запросов. Строки и комментарии не становятся вызовами.
use crate::*;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
pub struct Token {
    pub word: String,
    pub line: usize,
    pub pos: usize,
    pub end: usize,
}
fn lex(text: &str) -> impl Iterator<Item = (usize, regex::Match<'_>)> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"//[^\n]*|"(?:""|[^"])*"|'[^']*'|[\p{L}_][\p{L}\d_]*|\d+(?:\.\d+)?|[^\s]"#)
            .unwrap()
    });
    let mut line = 1;
    let mut from = 0;
    TOKEN.find_iter(text).filter_map(move |m| {
        line += text[from..m.start()]
            .bytes()
            .filter(|b| *b == b'\n')
            .count();
        from = m.start();
        (!m.as_str().starts_with("//")).then_some((line, m))
    })
}
pub fn tokens(text: &str) -> Vec<Token> {
    lex(text)
        .map(|(line, m)| Token {
            word: m.as_str().to_lowercase(),
            line,
            pos: m.start(),
            end: m.end(),
        })
        .collect()
}
pub fn w(t: &[Token], i: usize) -> &str {
    t.get(i).map_or("", |x| x.word.as_str())
}
fn ident(k: &str) -> bool {
    k.starts_with(|c: char| c.is_alphabetic() || c == '_')
}
pub fn declaration(k: &str) -> bool {
    matches!(k, "процедура" | "функция" | "procedure" | "function")
}
pub fn call(t: &[Token], i: usize) -> bool {
    let k = w(t, i);
    ident(k)
        && w(t, i + 1) == "("
        && !(i > 0 && declaration(w(t, i - 1)))
        && !matches!(
            k,
            "если"
                | "if"
                | "иначеесли"
                | "elsif"
                | "пока"
                | "while"
                | "возврат"
                | "return"
                | "и"
                | "или"
                | "не"
                | "and"
                | "or"
                | "not"
                | "новый"
                | "new"
                | "перед"
                | "после"
                | "вместо"
                | "изменениеиконтроль"
        )
}
#[derive(Default)]
pub struct Definitions {
    entries: BTreeMap<String, Vec<Definition>>,
    errors: BTreeMap<String, usize>,
}
struct Definition {
    path: std::sync::Arc<str>,
    scope: std::sync::Arc<str>,
    name: String,
    line: usize,
}
impl Definitions {
    pub fn from_graph(graph: &Graph) -> Self {
        let mut index = Self {
            errors: graph.error_scopes.clone(),
            ..Self::default()
        };
        for m in &graph.methods {
            index
                .entries
                .entry(m.name.clone())
                .or_default()
                .push(Definition {
                    path: m.path.as_str().into(),
                    scope: m.scope.as_str().into(),
                    name: m.spelling.clone(),
                    line: m.line,
                });
        }
        index
    }
    pub fn add(&mut self, path: &str, scope: &str, data: Result<String>) {
        let Ok(text) = data else {
            *self.errors.entry(scope.into()).or_default() += 1;
            return;
        };
        let path = std::sync::Arc::<str>::from(path);
        let scope = std::sync::Arc::<str>::from(scope);
        let mut start = None;
        for (line, token) in lex(&text) {
            let word = token.as_str();
            if let Some(line) = start.take()
                && ident(word)
            {
                self.entries
                    .entry(word.to_lowercase())
                    .or_default()
                    .push(Definition {
                        path: path.clone(),
                        scope: scope.clone(),
                        name: word.into(),
                        line,
                    });
            }
            // Не выделяем строки для остальных токенов модуля.
            if word.starts_with(['П', 'п', 'Ф', 'ф', 'F', 'f', 'P', 'p'])
                && declaration(&word.to_lowercase())
            {
                start = Some(line);
            }
        }
    }
    pub fn query(&self, a: &Value, scope: &str) -> Value {
        let query = a["query"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let rows = self
            .entries
            .get(&query)
            .into_iter()
            .flatten()
            .filter(|m| m.scope.as_ref() == scope)
            .map(|m| json!({"path":m.path.as_ref(),"line":m.line,"method":m.name}))
            .collect();
        let mut out = insights::page(rows, a);
        out["read_errors"] = json!(self.errors.get(scope).copied().unwrap_or_default());
        out
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Graph {
    methods: Vec<Method>,
    errors: Vec<String>,
    error_scopes: BTreeMap<String, usize>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Method {
    path: String,
    name: String,
    spelling: String,
    line: usize,
    owner: String,
    scope: String,
    calls: Vec<(String, String, usize)>,
    hooks: Vec<String>,
}
impl Graph {
    pub(crate) fn declarations(&self) -> impl Iterator<Item = (&str, &str, usize)> {
        self.methods
            .iter()
            .map(|m| (m.name.as_str(), m.spelling.as_str(), m.line))
    }
    pub fn add(&mut self, path: &str, scope: &str, data: Result<String>) {
        let Ok(data) = data else {
            self.errors.push(path.to_owned());
            *self.error_scopes.entry(scope.into()).or_default() += 1;
            return;
        };
        let t = tokens(&data);
        let mut current = None;
        let mut hooks = vec![];
        let owner = path
            .split('/')
            .collect::<Vec<_>>()
            .windows(2)
            .find(|p| p[0] == "CommonModules")
            .map_or("", |p| p[1])
            .to_lowercase();
        for (i, x) in t.iter().enumerate() {
            let k = x.word.as_str();
            if k == "&"
                && matches!(
                    w(&t, i + 1),
                    "перед"
                        | "после"
                        | "вместо"
                        | "изменениеиконтроль"
                        | "before"
                        | "after"
                        | "around"
                        | "changeandvalidate"
                )
            {
                hooks.push(w(&t, i + 3).trim_matches('"').to_owned());
            }
            if declaration(k) && ident(w(&t, i + 1)) {
                current = Some(self.methods.len());
                self.methods.push(Method {
                    path: path.into(),
                    scope: scope.into(),
                    name: w(&t, i + 1).into(),
                    spelling: data[t[i + 1].pos..t[i + 1].end].into(),
                    owner: owner.clone(),
                    line: x.line,
                    calls: vec![],
                    hooks: std::mem::take(&mut hooks),
                });
            } else if matches!(
                k,
                "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction"
            ) {
                current = None
            } else if let Some(n) = current
                && call(&t, i)
            {
                let prefix = if i >= 2 && w(&t, i - 1) == "." {
                    w(&t, i - 2)
                } else {
                    ""
                };
                self.methods[n]
                    .calls
                    .push((prefix.into(), k.into(), x.line));
            }
        }
    }
    pub fn merge(&mut self, other: Self) {
        self.methods.extend(other.methods);
        self.errors.extend(other.errors);
        for (scope, count) in other.error_scopes {
            *self.error_scopes.entry(scope).or_default() += count;
        }
    }
    pub fn query(&self, a: &Value) -> Result<Value> {
        let q = a["query"].as_str().unwrap().trim().to_lowercase();
        let (owner, name) = q.rsplit_once('.').unwrap_or(("", &q));
        let describe =
            |m: &Method| json!({"path":m.path,"line":m.line,"method":m.name,"extension":m.scope});
        // Вызов без квалификатора сначала разрешается в текущем модуле.
        let locals: BTreeSet<_> = self
            .methods
            .iter()
            .filter(|m| m.name == name)
            .map(|m| m.path.as_str())
            .collect();
        let mut rows = vec![];
        let mut total = 0;
        for m in &self.methods {
            if m.name != name
                || (!owner.is_empty() && m.owner != owner)
                || a["path"].as_str().is_some_and(|p| p != m.path)
                || a["extension"].as_str().is_some_and(|e| e != m.scope)
            {
                continue;
            }
            total += 1;
            if total <= a["offset"].as_u64().unwrap_or(0)
                || rows.len() >= a["limit"].as_u64().unwrap_or(20) as usize
            {
                continue;
            }
            let mut incoming = vec![];
            let mut hooks = vec![];
            for other in &self.methods {
                if other.hooks.iter().any(|h| h == name)
                    && other.path.ends_with(&m.path)
                    && !other.scope.is_empty()
                    && m.scope.is_empty()
                {
                    hooks.push(describe(other))
                }
                for (prefix, callee, line) in &other.calls {
                    if callee != name || !prefix.is_empty() && prefix != &m.owner {
                        continue;
                    }
                    let local = prefix.is_empty() && m.path == other.path;
                    if !local
                        && prefix.is_empty()
                        && (!m.owner.is_empty() || locals.contains(other.path.as_str()))
                    {
                        continue;
                    }
                    incoming.push(json!({"caller":describe(other),"line":line,"recursive":std::ptr::eq(other,m),"uncertain":!local && (prefix.is_empty()||other.scope!=m.scope)}))
                }
            }
            let outgoing:Vec<_>=m.calls.iter().map(|(p,n,line)|json!({"module":p,"method":n,"line":line,"recursive":n==name&&(p.is_empty()||p==&m.owner),"dynamic":matches!(n.as_str(),"выполнить"|"execute"|"вычислить"|"eval")})).collect();
            rows.push(json!({"declaration":describe(m),"incoming":incoming,"outgoing":outgoing,"hooks":hooks,"intercepts":m.hooks}));
        }
        Ok(json!({"total":total,"rows":rows,"unreadable":self.errors,"analysis":"static"}))
    }
}
// Считаем только запятые верхнего уровня. Вложенные вызовы могут иметь собственные аргументы.
fn arity(t: &[Token]) -> Option<usize> {
    let mut depth = 0;
    let mut count = 0;
    for (i, x) in t.iter().enumerate() {
        match x.word.as_str() {
            "(" => depth += 1,
            ")" if depth == 0 => return Some(if i == 0 { 0 } else { count + 1 }),
            ")" => depth -= 1,
            "," if depth == 0 => count += 1,
            _ => {}
        }
    }
    None
}
pub fn check(a: &Value) -> Result<Value> {
    let book = platform::book().ok();
    let entries: Vec<Value> = serde_json::from_str(include_str!("bsl.json")).unwrap();
    let text = a["code"].as_str().unwrap();
    let t = tokens(text);
    let local: BTreeSet<_> = t
        .iter()
        .enumerate()
        .filter(|(_, x)| declaration(&x.word))
        .map(|(i, _)| w(&t, i + 1))
        .collect();
    let mut types = BTreeMap::new();
    let mut problems = vec![];
    let mut checked = 0;
    let mut context = a["context"].as_str().unwrap_or("").to_lowercase();
    for (i, x) in t.iter().enumerate() {
        let k = x.word.as_str();
        // Локальные типы одной процедуры не должны переходить в другую.
        if declaration(k) {
            types.clear();
        }
        if matches!(
            k,
            "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction"
        ) {
            context = a["context"].as_str().unwrap_or("").to_lowercase();
        }
        if k == "&" {
            match w(&t, i + 1) {
                "наклиенте" | "atclient" => context = "client".into(),
                "насервере" | "насерверебезконтекста" | "atserver" | "atservernocontext" => {
                    context = "server".into()
                }
                _ => {}
            }
        }
        if w(&t, i + 1) == "=" {
            if matches!(w(&t, i + 2), "новый" | "new") {
                types.insert(k, w(&t, i + 3));
            } else {
                types.remove(k);
            }
        }
        if !call(&t, i) || (i > 0 && matches!(w(&t, i - 1), "новый" | "new" | "&")) {
            continue;
        }
        let member = i >= 2 && w(&t, i - 1) == ".";
        if !member && local.contains(k) {
            continue;
        }
        let name = if member {
            let Some(ty) = types.get(w(&t, i - 2)) else {
                continue;
            };
            format!("{ty}.{k}")
        } else {
            k.to_string()
        };
        let mut warn = |kind: &str, confidence: &str| {
            problems.push(json!({"line":x.line,"name":name,"kind":kind,"confidence":confidence}))
        };
        let builtin = entries.iter().find(|e| {
            ["Name", "NameEn"]
                .iter()
                .any(|n| e[n].as_str().is_some_and(|v| v.to_lowercase() == name))
        });
        let page = book.and_then(|b| b.exact(&name));
        if page.is_none() && builtin.is_none() {
            warn("unknown", "possible");
            continue;
        }
        checked += 1;
        if let Some(p) = page {
            let lower = p.to_lowercase();
            if lower.contains("устарел")
                || lower.contains("не рекомендуется использовать")
                || lower.contains("для сохранения функциональной совместимости")
                || lower.contains("оставлен для совместимости")
            {
                warn("deprecated", "possible")
            }
            if let Some((_, tail)) = lower.split_once("доступность:") {
                let access = tail.split('.').next().unwrap_or("");
                if context == "client" && !access.contains("клиент")
                    || context == "server" && !access.contains("сервер")
                {
                    warn("context", "possible")
                }
            }
        }
        if let Some(actual) = arity(&t[i + 2..]) {
            if let Some(params) = builtin.and_then(|b| b["Parameters"].as_str()) {
                let required = params.matches("(обязат.").count();
                let optional = params.matches("(необязат.").count();
                if (required + optional > 0 && (actual < required || actual > required + optional))
                    || (actual > 0
                        && builtin.is_some_and(|e| {
                            e["Syntax"].as_str().is_some_and(|s| s.ends_with("()"))
                        }))
                {
                    warn("arity", "possible")
                }
            } else if let Some(sig) = page
                .and_then(|p| p.split_once("Синтаксис:"))
                .and_then(|(_, p)| p.split_once('('))
                .and_then(|(_, p)| p.split_once(')'))
                .map(|(p, _)| p)
                && !sig.contains("...")
                && actual > sig.matches('<').count()
            {
                warn("arity", "possible")
            }
        }
    }
    Ok(json!({"checked":checked,"hbk":book.is_some(),"diagnostics":problems,"analysis":"static"}))
}
impl Graph {
    fn dispatch_id(&self, id: usize) -> Value {
        let m = &self.methods[id];
        json!({"path":m.path,"method":m.name,"line":m.line,"extension":m.scope})
    }
    pub fn dispatch(&self, name: &str, a: &Value) -> Result<Value> {
        if name == "method_calls" {
            return self.query(a);
        }
        let scope = a["extension"].as_str().unwrap_or("");
        let mut local = BTreeMap::new();
        let mut qualified = BTreeMap::new();
        for (i, m) in self
            .methods
            .iter()
            .enumerate()
            .filter(|(_, m)| m.scope == scope)
        {
            local
                .entry((&m.path, &m.name))
                .or_insert_with(Vec::new)
                .push(i);
            if !m.owner.is_empty() {
                qualified
                    .entry((&m.owner, &m.name))
                    .or_insert_with(Vec::new)
                    .push(i)
            }
        }
        if name == "find_dead_code" {
            let used: BTreeSet<_> = self
                .methods
                .iter()
                .flat_map(|m| m.calls.iter().map(|(_, n, _)| n))
                .collect();
            let rows = self
                .methods
                .iter()
                .enumerate()
                .filter(|(_, m)| m.scope == scope && !used.contains(&m.name) && m.hooks.is_empty())
                .map(|(i, _)| self.dispatch_id(i))
                .collect();
            let mut result = insights::page(rows, a);
            result["warning"] =
                json!("Возможны обработчики событий, внешние и динамические вызовы");
            return Ok(result);
        }
        let find = |field: &str| -> Result<usize> {
            let q = a[field].as_str().unwrap().to_lowercase();
            let (owner, n) = q.rsplit_once('.').unwrap_or(("", &q));
            let mut hits = self.methods.iter().enumerate().filter(|(_, m)| {
                m.scope == scope && m.name == n && (owner.is_empty() || m.owner == owner)
            });
            let (id, _) = hits.next().ok_or_else(|| format!("Метод {q} не найден"))?;
            if hits.next().is_some() {
                return Err(format!("Неоднозначный метод {q}"));
            }
            Ok(id)
        };
        let start = find("from")?;
        let end = find("to")?;
        let mut queue = std::collections::VecDeque::from([start]);
        let mut parents = BTreeMap::from([(start, (start, 0))]);
        while let Some(i) = queue.pop_front() {
            if i == end {
                break;
            }
            let m = &self.methods[i];
            for (prefix, n, line) in &m.calls {
                let hits = if prefix.is_empty() {
                    local.get(&(&m.path, n))
                } else {
                    qualified.get(&(prefix, n))
                };
                if let Some([next]) = hits.map(Vec::as_slice)
                    && let std::collections::btree_map::Entry::Vacant(e) = parents.entry(*next)
                {
                    e.insert((i, *line));
                    queue.push_back(*next)
                }
            }
        }
        let mut path = vec![];
        let mut pos = end;
        while let Some(&(prev, line)) = parents.get(&pos) {
            let mut v = self.dispatch_id(pos);
            if pos != start {
                v["caller_line"] = json!(line)
            }
            path.push(v);
            if pos == start {
                break;
            }
            pos = prev
        }
        path.reverse();
        Ok(json!({"path":path,"errors":self.errors,"resolution":"local_and_qualified_only"}))
    }
}
