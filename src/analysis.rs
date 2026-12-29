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
pub fn tokens(text: &str) -> Vec<Token> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"//[^\n]*|"(?:""|[^"])*"|'[^']*'|[\p{L}_][\p{L}\d_]*|\d+(?:\.\d+)?|[^\s]"#)
            .unwrap()
    });
    let mut line = 1;
    let mut from = 0;
    let mut out = vec![];
    for m in TOKEN.find_iter(text) {
        line += text[from..m.start()]
            .bytes()
            .filter(|b| *b == b'\n')
            .count();
        from = m.start();
        if !m.as_str().starts_with("//") {
            out.push(Token {
                word: m.as_str().to_lowercase(),
                line,
                pos: m.start(),
                end: m.end(),
            })
        }
    }
    out
}
pub fn w(t: &[Token], i: usize) -> &str {
    t.get(i).map_or("", |x| x.word.as_str())
}
fn ident(k: &str) -> bool {
    k.starts_with(|c: char| c.is_alphabetic() || c == '_')
}
fn declaration(k: &str) -> bool {
    matches!(k, "процедура" | "функция" | "procedure" | "function")
}
fn call(t: &[Token], i: usize) -> bool {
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
pub struct Graph {
    methods: Vec<Method>,
    errors: Vec<String>,
}
struct Method {
    path: String,
    name: String,
    line: usize,
    owner: String,
    scope: String,
    calls: Vec<(String, String, usize)>,
    hooks: Vec<String>,
}
impl Graph {
    pub fn add(&mut self, path: &str, scope: &str, data: Result<String>) {
        let Ok(data) = data else {
            self.errors.push(path.to_owned());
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
