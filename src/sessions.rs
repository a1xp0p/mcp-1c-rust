use crate::*;
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
    time::Instant,
};

#[derive(Default)]
pub struct Sessions(Mutex<BTreeMap<String, Entry>>);
struct Entry {
    last: Instant,
    rows: Vec<Value>,
    bytes: usize,
}
pub fn allowed(name: &str) -> bool {
    matches!(
        name,
        "analyze_query"
            | "check_bsl"
            | "search_code"
            | "method_calls"
            | "object_dossier"
            | "role_rights"
            | "find_object"
            | "read_module"
            | "validate_query_offline"
            | "find_event_subscriptions"
            | "index_status"
    ) || insights::local(name)
        && !name.starts_with("analysis_")
        && !matches!(
            name,
            "index_refresh"
                | "compare_configurations"
                | "git_history"
                | "git_blame"
                | "review_changes"
        )
}
impl Sessions {
    fn active(&self) -> Result<MutexGuard<'_, BTreeMap<String, Entry>>> {
        let mut all = self.0.lock().map_err(|_| "Сессии недоступны")?;
        all.retain(|_, entry| entry.last.elapsed().as_secs() < 900);
        Ok(all)
    }
    fn id(a: &Value) -> &str {
        a["session"].as_str().unwrap_or("")
    }
    pub fn check(&self, a: &Value) -> Result<()> {
        self.active()?
            .get(Self::id(a))
            .map(|_| ())
            .ok_or("Сессия не найдена".into())
    }
    pub fn append(&self, a: &Value, rows: Vec<Value>, size: usize) -> Result<Value> {
        let mut all = self.active()?;
        let e = all.get_mut(Self::id(a)).ok_or("Сессия не найдена")?;
        if e.bytes + size > 4 * 1024 * 1024 || e.rows.len() + rows.len() > 128 {
            return Err("Лимит сессии 4 МиБ и 128 операций".into());
        }
        let start = e.rows.len();
        e.rows.extend(rows);
        e.bytes += size;
        e.last = Instant::now();
        Ok(json!({"offset":start,"total":e.rows.len(),"bytes":e.bytes}))
    }
    pub fn control(&self, name: &str, a: &Value) -> Result<Value> {
        let mut all = self.active()?;
        if name == "analysis_start" {
            if all.len() >= 8 {
                return Err("Закройте одну из сессий".into());
            }
            let id = uuid::Uuid::new_v4().to_string();
            all.insert(
                id.clone(),
                Entry {
                    last: Instant::now(),
                    rows: vec![],
                    bytes: 0,
                },
            );
            return Ok(json!({"session":id,"idle_seconds":900}));
        }
        let id = Self::id(a);
        if name == "analysis_end" {
            return Ok(json!({"removed":all.remove(id).is_some()}));
        }
        let e = all.get_mut(id).ok_or("Сессия не найдена")?;
        e.last = Instant::now();
        let mut out = insights::page(e.rows.clone(), a);
        for row in out["rows"].as_array_mut().unwrap() {
            let v = &mut row["result"];
            if a["detail"] == "brief" {
                *v = json!({"total":v.get("total").cloned().or_else(||v.as_array().map(|x|json!(x.len()))),"bytes":v.to_string().len()})
            } else if let Some(fields) = a["fields"].as_array()
                && let Some(m) = v.as_object_mut()
            {
                m.retain(|k, _| fields.iter().any(|f| f == k))
            }
        }
        if let Some(max) = a["max_chars"].as_u64() {
            let mut length = out.to_string().chars().count() as u64;
            if length > max {
                out["truncated"] = json!(true);
                length += 17;
                while length > max {
                    let Some(last) = out["rows"].as_array_mut().unwrap().pop() else {
                        return Err("Увеличьте max_chars или укажите detail=brief".into());
                    };
                    length = length.saturating_sub(last.to_string().chars().count() as u64);
                }
                if out["rows"].as_array().unwrap().is_empty() {
                    return Err("Увеличьте max_chars или укажите detail=brief".into());
                }
            }
        }
        Ok(out)
    }
}
