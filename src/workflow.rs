//! Наборы только локальных операций. Параметры каждого шага проверяет Server::execute.
use super::*;

pub fn plan(args: &Value) -> Result<Vec<(&'static str, Value)>> {
    let mut steps = Vec::new();
    let limit = args["limit"].as_u64().unwrap_or(20);
    let mut add = |name, keys: &str| {
        let mut params = json!({"limit":limit});
        for key in keys.split_whitespace() {
            if let Some(value) = args.get(key) {
                params[key] = value.clone()
            }
        }
        steps.push((name, params));
    };
    match args["mode"].as_str() {
        Some("debug") => {
            add("method_calls", "path query extension");
            add("analyze_flow", "path query extension");
            add("analyze_bsl", "path extension");
        }
        Some("performance") => {
            add("find_calls_in_loop", "path extension");
            add("extract_queries", "path extension");
            add("analyze_bsl", "path extension");
        }
        Some("impact") => {
            add("impact_analysis", "query field extension");
            add("find_references", "query extension");
        }
        Some("testing") => {
            steps.push(("test_report", json!({"limit":limit,"mode":"failed"})));
            if args["details"] == true {
                add_diagnostics(&mut steps, args, limit);
            }
        }
        _ => return Err("mode: debug, performance, impact или testing".into()),
    }
    if let Some(content) = args.get("content") {
        steps.push(("analyze_log", json!({"content":content,"limit":limit})));
    }
    Ok(steps)
}

fn add_diagnostics(steps: &mut Vec<(&'static str, Value)>, args: &Value, limit: u64) {
    let mut params = json!({"limit":limit});
    if let Some(path) = args.get("path") {
        params["path"] = path.clone()
    }
    steps.push(("diagnostic_report", params));
}
