use super::*;
// Имена и обязательные параметры совместимы с каталогом MCP-1C.
pub fn list() -> Vec<Value> {
    [
        (
            "review_module",
            "Проведи ревью модуля объекта, проверь права, блокировки и транзакции.",
            "object_type object_name",
        ),
        (
            "write_posting",
            "Предложи алгоритм проведения документа по структуре метаданных.",
            "document_name",
        ),
        (
            "optimize_query",
            "Разбери запрос 1С и предложи оптимизацию с сохранением результата.",
            "query",
        ),
        (
            "explain_config",
            "Объясни назначение конфигурации по дереву метаданных и подсистемам.",
            "",
        ),
        (
            "analyze_error",
            "Определи причины ошибки и предложи способы проверки.",
            "error_text",
        ),
        (
            "find_duplicates",
            "Найди дублирующуюся логику в модулях объекта.",
            "object_type object_name",
        ),
        (
            "write_report",
            "Опиши структуру и запрос отчёта 1С.",
            "description",
        ),
        (
            "explain_object",
            "Объясни назначение, реквизиты и связи объекта.",
            "object_type object_name",
        ),
        (
            "1c_query_syntax",
            "Объясни синтаксис запросов 1С с учётом виртуальных таблиц и параметров.",
            "",
        ),
        (
            "1c_metadata_navigation",
            "Покажи порядок изучения метаданных, объектов, форм и модулей.",
            "",
        ),
        (
            "1c_development_workflow",
            "Составь план разработки и проверок для задачи 1С.",
            "task",
        ),
    ]
    .into_iter()
    .map(|(name, description, args)| {
        let arguments: Vec<_> = args
            .split_whitespace()
            .map(|n| json!({"name":n,"required":true}))
            .collect();
        json!({"name":name,"description":description,"arguments":arguments})
    })
    .chain(skills::list().into_iter().map(|s| {
        json!({
            "name":s["name"],"description":s["description"],
            "arguments":[{"name":"task","required":true}]
        })
    }))
    .collect()
}
pub fn get(p: &Value) -> Option<Value> {
    let prompt = list().into_iter().find(|x| x["name"] == p["name"])?;
    let mut text = prompt["description"].as_str()?.to_owned();
    if let Some((_, guide)) = skills::ALL.iter().find(|(name, _)| prompt["name"] == *name) {
        text.push_str("\n\n");
        text.push_str(skills::body(guide));
    }
    for arg in prompt["arguments"].as_array()? {
        let name = arg["name"].as_str()?;
        let value = p["arguments"][name].as_str()?.trim();
        if value.is_empty() {
            return None;
        }
        text.push_str(&format!("\n{name}: {value}"));
    }
    Some(json!({"messages":[{"role":"user","content":{"type":"text","text":text}}]}))
}
