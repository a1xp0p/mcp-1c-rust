//! Ранжируем методы по BM25. Поиск по строкам сохраняет точные номера в исходном файле.
use super::*;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
static METHOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:асинх|async)\s+)?(?:процедура|функция|procedure|function)\s+(\w+)")
        .unwrap()
});
static END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:конецпроцедуры|конецфункции|endprocedure|endfunction)\b").unwrap()
});
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w+").unwrap());
static NAMES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    let rows: Vec<Value> = serde_json::from_str(include_str!("bsl.json")).unwrap();
    let mut names = BTreeMap::new();
    for r in rows {
        if let (Some(en), Some(ru)) = (r["NameEn"].as_str(), r["Name"].as_str()) {
            names.insert(en.to_lowercase(), ru.to_lowercase());
        }
    }
    names
});
fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    WORD.find_iter(s).map(|w| {
        let key = w.as_str().to_lowercase();
        NAMES.get(&key).cloned().unwrap_or(key)
    })
}
pub fn selected(path: &str, a: &Value) -> bool {
    if let Some(p) = a["path"].as_str()
        && !(path == p || p.ends_with('/') && path.starts_with(p))
    {
        return false;
    }
    let lower = path.to_lowercase();
    let parts: Vec<_> = lower.split('/').collect();
    if let Some(ns) = a["namespace"].as_str()
        && (ns != "ext"
            || !parts
                .iter()
                .any(|p| matches!(*p, "extensions" | "расширения")))
    {
        return false;
    }
    if let Some(m) = a["module"].as_str() {
        let name = match m {
            "МодульОбъекта" => "ObjectModule",
            "МодульМенеджера" => "ManagerModule",
            "МодульНабораЗаписей" => "RecordSetModule",
            "МодульФормы" | "Модуль" => "Module",
            other => other,
        };
        if !lower.ends_with(&format!("/{}.bsl", name.to_lowercase())) {
            return false;
        }
    }
    if let Some(c) = a["category"].as_str() {
        let kind = match c.trim().to_lowercase().as_str() {
            "справочник" | "справочники" => "catalog".to_owned(),
            "документ" | "документы" => "document".to_owned(),
            "общиймодуль" | "общиемодули" => "commonmodule".to_owned(),
            "обработка" | "обработки" => "dataprocessor".to_owned(),
            "отчет" | "отчеты" => "report".to_owned(),
            "регистрсведений" | "регистрысведений" => {
                "informationregister".to_owned()
            }
            "регистрнакопления" | "регистрынакопления" => {
                "accumulationregister".to_owned()
            }
            s => s.trim_end_matches('s').to_owned(),
        };
        if !parts.iter().any(|p| p.trim_end_matches('s') == kind) {
            return false;
        }
    }
    true
}
struct Hit {
    path: String,
    method: String,
    line: usize,
    snippet: String,
    len: usize,
    counts: Vec<usize>,
}
pub struct Ranker {
    terms: Vec<String>,
    all: bool,
    docs: usize,
    total: usize,
    df: Vec<usize>,
    hits: Vec<Hit>,
}
impl Ranker {
    pub fn new(a: &Value, all: bool) -> Result<Self> {
        let terms: BTreeSet<_> = if all {
            if a.get("query").is_some() {
                return Err("В all_of используйте только terms".into());
            }
            a["terms"]
                .as_array()
                .ok_or("Укажите terms")?
                .iter()
                .map(|s| s.as_str().unwrap().to_lowercase())
                .collect()
        } else {
            words(a["query"].as_str().unwrap_or_default()).collect()
        };
        if !(if all { 2 } else { 1 }..=16).contains(&terms.len())
            || terms
                .iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > 256 || s.contains(['\n', '\r']))
        {
            return Err("Проверьте число и длину поисковых признаков".into());
        }
        Ok(Self {
            df: vec![0; terms.len()],
            terms: terms.into_iter().collect(),
            all,
            docs: 0,
            total: 0,
            hits: vec![],
        })
    }
    pub fn scan(&mut self, path: &str, data: &str) {
        let lines: Vec<_> = data.lines().collect();
        let mut start = 0;
        let mut method = "";
        for (i, line) in lines.iter().enumerate() {
            if let Some(c) = METHOD.captures(line.trim_start_matches('\u{feff}')) {
                self.record(path, method, start, &lines[start..i]);
                start = i;
                method = c.get(1).unwrap().as_str();
            } else if END.is_match(line) {
                self.record(path, method, start, &lines[start..=i]);
                start = i + 1;
                method = "";
            }
        }
        self.record(path, method, start, &lines[start..])
    }
    fn record(&mut self, path: &str, method: &str, start: usize, lines: &[&str]) {
        if lines.is_empty() || self.all && method.is_empty() {
            return;
        }
        let mut counts = vec![0; self.terms.len()];
        let mut len = 0;
        let mut first = None;
        for (i, line) in lines.iter().enumerate() {
            if self.all {
                let lower = line.to_lowercase();
                for (j, t) in self.terms.iter().enumerate() {
                    if lower.contains(t) {
                        counts[j] += 1;
                        first.get_or_insert(i);
                    }
                }
            } else {
                for w in words(line) {
                    len += 1;
                    if let Ok(j) = self.terms.binary_search(&w) {
                        counts[j] += 1;
                        first.get_or_insert(i);
                    }
                }
            }
        }
        if self.all && counts.contains(&0) {
            return;
        }
        self.docs += 1;
        self.total += len;
        let Some(i) = first else { return };
        for (df, count) in self.df.iter_mut().zip(&counts) {
            *df += usize::from(*count > 0)
        }
        self.hits.push(Hit {
            path: path.to_owned(),
            method: method.to_owned(),
            line: start + i + 1,
            snippet: lines[i].chars().take(1000).collect(),
            len,
            counts,
        });
    }
    pub fn results(self, limit: usize) -> Value {
        let avg = (self.total as f64 / self.docs.max(1) as f64).max(1.0);
        let mut ranked: Vec<_> = self
            .hits
            .into_iter()
            .map(|h| {
                let norm = 1.2 * (0.25 + 0.75 * h.len as f64 / avg);
                let score = h
                    .counts
                    .iter()
                    .zip(&self.df)
                    .map(|(&n, &df)| {
                        let idf = ((self.docs as f64 + 1.0) / (df as f64 + 0.5)).ln();
                        idf * (n as f64 * 2.2) / (n as f64 + norm)
                    })
                    .sum::<f64>();
                (score, h)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        Value::Array(ranked.into_iter().take(limit).map(|(score,h)|json!({"path":h.path,"method":h.method,"line":h.line,"text":h.snippet,"score":score})).collect())
    }
}
