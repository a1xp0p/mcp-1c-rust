//! Общее ядро для stdio и встраивания. Никаких зависимостей от PIM или Tauri.
mod analysis;
mod bases;
mod cache;
pub mod cli;
mod details;
mod development;
pub mod diagnostics;
mod dump;
pub mod epf;
mod extensions;
#[cfg(feature = "project")]
mod external;
mod forms;
#[cfg(all(windows, feature = "gui"))]
mod gui;
mod help;
mod http;
mod index;
mod insights;
mod jobs;
#[cfg(all(windows, feature = "gui"))]
pub mod launcher;
mod live;
pub mod memory;
mod metadata;
mod ordinary;
mod platform;
#[cfg(feature = "project")]
pub mod project;
mod prompts;
mod queries;
mod query;
mod records;
mod reference;
mod reports;
mod sessions;
mod skills;
mod workflow;
mod xml_tools;
pub fn is_mutation(name: &str) -> bool {
    records::is_mutation(name) || matches!(name, "execute_bsl" | "job_cancel" | "job_run")
}
pub mod rpc;
mod schema;
mod search;
pub use dump::Dump;
pub use http::Connection;
use serde_json::{Value, json};
/// Уведомление о лицензии для приложений, распространяющих библиотеку.
pub const LICENSE: &str = concat!(
    include_str!("../LICENSE"),
    "\n",
    include_str!("../THIRD_PARTY_NOTICES.md")
);
pub type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub struct Server {
    pub journal: diagnostics::Journal,
    pub label: String,
    pub memory: Option<memory::Store>,
    pub bases: std::collections::BTreeMap<String, Server>,
    pub online: Option<Connection>,
    pub dump: Option<Dump>,
    #[cfg(feature = "project")]
    pub project: Option<project::Project>,
}

// Один реестр задаёт имена, доступность и проверку входа для обоих клиентов.
impl Server {
    pub fn tools(&self) -> Vec<Value> {
        if !self.bases.is_empty() {
            return self.named_tools();
        }
        let mut tools = Self::catalog_mode(
            self.online.is_some(),
            self.dump.is_some(),
            self.online.as_ref().is_some_and(Connection::full_access),
            self.online
                .as_ref()
                .is_some_and(Connection::execution_access),
        );
        if self.online.as_ref().is_some_and(|c| !c.is_http()) {
            tools.retain(|t| {
                !matches!(
                    t["name"].as_str(),
                    Some(
                        "service_info"
                            | "job_diagnose"
                            | "extension_inventory"
                            | "read_record"
                            | "compare_records"
                            | "query_package"
                            | "live_extensions"
                    )
                )
            });
        }
        if let Some(d) = &self.dump {
            tools.retain(|t| match t["name"].as_str() {
                Some("diagnostic_report") => d.6.sarif.is_some(),
                Some("test_report") => d.6.junit.is_some(),
                _ => true,
            });
        }
        if let Some(store) = &self.memory {
            tools.extend(store.tools())
        }
        #[cfg(feature = "project")]
        if self.project.is_some() {
            return tools.into_iter().chain(project::tools()).collect();
        }
        tools
    }
    pub fn catalog(online: bool, dump: bool) -> Vec<Value> {
        Self::catalog_access(online, dump, false)
    }
    // Режим выбирается владельцем подключения. Ни один аргумент модели не может его изменить.
    pub fn catalog_access(online: bool, dump: bool, full: bool) -> Vec<Value> {
        Self::catalog_mode(online, dump, full, false)
    }
    fn catalog_mode(online: bool, dump: bool, full: bool, execute: bool) -> Vec<Value> {
        let mut list = vec![];
        let mut add = |name: &str, description: &str, fields: &str| {
            let mut props = json!({});
            let mut required = vec![];
            for field in fields.split_whitespace() {
                let k = field.trim_end_matches('?');
                if field == k {
                    required.push(k)
                }
                props[k] = match k {
                    "steps" => {
                        json!({"type":"array","items":{"type":"object"},"maxItems":16,"minItems":1})
                    }
                    "max_chars" => json!({"type":"integer","minimum":128,"maximum":4194304}),
                    "line" => json!({"type":"integer","minimum":1}),
                    "result_indices" => {
                        json!({"type":"array","items":{"type":"integer","minimum":0},"uniqueItems":true})
                    }
                    "timeout" => json!({"type":"integer","minimum":1,"maximum":120}),
                    "row_limit" | "limit" => json!({"type":"integer","minimum":1,"maximum":1000}),
                    "confirm" | "details" | "include_references" | "cross_branch_only" => {
                        json!({"type":"boolean"})
                    }
                    "subsystem_content_limit"
                    | "predefined_limit"
                    | "exchange_content_limit"
                    | "common_content_limit" => {
                        json!({"type":"integer","minimum":1,"maximum":500})
                    }
                    "offset"
                    | "subsystem_content_offset"
                    | "predefined_offset"
                    | "exchange_content_offset"
                    | "common_content_offset" => json!({"type":"integer","minimum":0}),
                    "values" | "sections" | "parameters" | "organization" | "period" => {
                        json!({"type":"object"})
                    }
                    "fields" | "event" | "terms" => {
                        json!({"type":"array","items":{"type":"string"}})
                    }
                    _ => json!({"type":"string"}),
                };
            }
            if dump
                && matches!(
                    name,
                    "get_metadata_tree"
                        | "get_object_structure"
                        | "get_configuration_info"
                        | "get_form_structure"
                        | "metadata_summary"
                        | "find_event_subscriptions"
                        | "analyze_subsystems"
                        | "search_code"
                )
            {
                props["extension"] = json!({"type":"string","description":"Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации."});
            }
            if matches!(
                name,
                "get_form_structure"
                    | "get_object_structure"
                    | "metadata_summary"
                    | "object_dossier"
            ) {
                props["section"] = json!({"type":"string","description":"Раздел для постраничного чтения, например elements, attributes, commands, events, parameters, dynamic_lists, fields, tabularParts, properties"});
                props["offset"] = json!({"type":"integer","minimum":0});
                props["limit"] = json!({"type":"integer","minimum":1,"maximum":1000});
            }
            schema::describe(name, &mut props);
            list.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}))
        };
        for &(n, d, f) in development::TOOLS {
            add(n, d, f)
        }
        if online {
            add(
                "job_diagnose",
                "Диагностика JOB-DIAG-1, job_kind background или scheduled, местное время ГГГГ-ММ-ДДTчч:мм:сс",
                "job_kind job_id start_date end_date",
            );
            if execute {
                for &(n, d, f) in jobs::EXEC {
                    add(n, d, f)
                }
            }
        }
        for &(n, d, f) in insights::GLOBAL {
            add(n, d, f)
        }
        if dump {
            add(
                "workflow_check",
                "Сводка XML без записи. debug (path и query метода), performance (path), impact (query объекта), testing (JUnit, details=true для SARIF). content — фрагмент техжурнала",
                "mode path? query? field? extension? content? details? limit?",
            );
            for &(n, d, f) in insights::LOCAL {
                if n != "compare_configurations" {
                    add(n, d, f)
                }
            }
        }
        add(
            "xml_validate",
            "Статическая проверка XML 1С в памяти. kind: form, skd, role, cfe, meta",
            "kind content",
        );
        add(
            "xml_patch",
            "Заменить текст одного листового элемента по полному пути локальных имён через / и точному expected. Возвращает XML без записи",
            "kind content path expected replacement",
        );
        add(
            "form_patterns",
            "Компоновка форм: document, catalog, list, processing, wizard, all",
            "selection?",
        );
        add(
            "bsl_syntax_help",
            "Справка BSL по русскому или английскому названию, синтаксис, параметры и пример",
            "query",
        );
        add(
            "platform_help",
            "Поиск типов, методов и свойств в локальном shcntx_ru.hbk",
            "query offset? limit?",
        );
        add(
            "check_bsl",
            "Статические предупреждения BSL, context client или server",
            "code context?",
        );
        if dump {
            add(
                "method_calls",
                "Объявления, входящие, исходящие вызовы и перехваты по имени Метод или Модуль.Метод",
                "query path? extension? offset? limit?",
            );
        }
        if online {
            add(
                "benchmark_query",
                "Время одного чтения с учётом HTTP",
                "query parameters? limit?",
            );
            add(
                "compare_query_results",
                "Сравнить две упорядоченные выборки в пределах limit",
                "query other parameters? limit?",
            );
        }
        if online || dump {
            add("get_configuration_info", "Сведения о конфигурации 1С", "");
            add(
                "get_metadata_tree",
                "Число объектов по видам или список по точному ключу filter",
                "filter?",
            );
            add(
                "get_object_structure",
                "Структура объекта 1С. Например Catalog или Document",
                "object_type object_name subsystem_content_offset? subsystem_content_limit?",
            );
            add(
                "get_form_structure",
                "Структура формы 1С. Имя формы доступно для XML",
                "object_type object_name form_name?",
            );
            add(
                "environment_passport",
                "Сведения об источниках и конфигурации",
                "",
            );
            add(
                "analyze_subsystems",
                "Состав подсистем. action: containing, intersections или orphans",
                "action object? object_type? cross_branch_only? scope? details?",
            );
        }
        if dump {
            add(
                "validate_query_offline",
                "Локальная сверка запроса с метаданными, без выполнения",
                "query extension?",
            );
        }
        if online {
            add(
                "service_info",
                "Версия HTTP-сервиса и доступные права текущего подключения",
                "",
            );
            add(
                "extension_inventory",
                "Список установленных расширений и версий без передачи кода",
                "",
            );
            add(
                "read_record",
                "Прочитать элемент справочника или документ по UUID. fields — имена реквизитов и табличных частей. version нужна для изменений.",
                "object_type object_name uuid fields?",
            );
            add(
                "compare_records",
                "Сравнить два объекта одного типа по выбранным реквизитам",
                "object_type object_name uuid other_uuid fields",
            );
            if full {
                add(
                    "create_record",
                    "Создать элемент справочника или непроведённый документ. values — объект реквизитов (строка, число, булево или {type:date|reference|enum,value:...}), sections — объект массивов строк табличных частей. Только по явному поручению пользователя, confirm=true.",
                    "object_type object_name values sections? confirm",
                );
                add(
                    "update_record",
                    "Изменить перечисленные реквизиты объекта с версией из read_record. sections заменяет только переданные табличные части целиком. Требуется confirm=true.",
                    "object_type object_name uuid expected_version values sections? confirm",
                );
                add(
                    "delete_record",
                    "Пометить объект на удаление. Объект останется в базе. Физическое удаление недоступно. Только по явному поручению, confirm=true.",
                    "object_type object_name uuid expected_version confirm",
                );
            }
            add(
                "live_extensions",
                "Установленные CFE и их модули из HTTP. Для поиска укажите query, для чтения — extension_module из списка.",
                "extension? extension_module? query? offset? limit?",
            );
            add(
                "query_package",
                "query_package/1: возрастающие индексы операторов с нуля, parameters — объект типизированных значений. protocol=legacy только для локального CFE 0.10.0",
                "query parameters? result_indices? row_limit? timeout? protocol?",
            );
            add(
                "get_storage_structure",
                "Таблицы и индексы объекта 1С",
                "object_type object_name",
            );
            add(
                "count_records",
                "Число записей Catalog или Document с фильтрами",
                "object_type object_name period? organization?",
            );
            add(
                "execute_query",
                "Чтение 1С. Один запрос ВЫБРАТЬ или SELECT",
                "query parameters? limit? include_references?",
            );
            add(
                "validate_query",
                "Проверить синтаксис без выполнения",
                "query",
            );
            add(
                "get_event_log",
                "Журнал регистрации 1С",
                "start_date? end_date? level? event? user? limit?",
            );
        }
        if dump {
            add(
                "list_extensions",
                "Вложенные расширения XML с однозначными ключами, именами и путями",
                "",
            );
            add(
                "metadata_summary",
                "Сводка XML. Укажите kind (configuration, object, subsystem), object_type и name",
                "kind? object_type? name? subsystem_content_offset? subsystem_content_limit? predefined_limit? predefined_offset? exchange_content_limit? exchange_content_offset? common_content_limit? common_content_offset?",
            );
            add(
                "find_event_subscriptions",
                "Подписки XML на объект и его менеджер, включая определяемые типы и все объекты вида",
                "name object_type?",
            );
            add(
                "search_code",
                "Поиск BSL (exact, regex, fts, smart, all_of). Результаты в rows. При has_more передайте next_offset как offset",
                "query? mode? terms? path? limit? offset? category? module? namespace?",
            );
            add(
                "reload_dump",
                "Обновить индекс после изменения XML и состава файлов BSL",
                "",
            );
            add(
                "index_status",
                "Состав индекса, время с обходом каталогов, повторное использование XML и BSL, состояние графа вызовов (graph_loaded), ошибки",
                "offset? limit?",
            );
            add(
                "find_object",
                "Метаданные и модули по имени, синониму, полному имени или GUID",
                "query extension? limit? offset?",
            );
            add(
                "read_module",
                "Чтение BSL по path из поиска или modules. Для расширения укажите extension, offset с нуля",
                "path extension? offset? limit?",
            );
            add(
                "object_dossier",
                "Связи, регистры движений и СКД отчёта. Укажите полное имя или GUID",
                "query extension?",
            );
            add(
                "role_rights",
                "Явные права и RLS. role — имя роли, query — полное имя объекта. Без query также шаблоны и настройки",
                "role? query? extension? offset? limit?",
            );
            add(
                "object_markdown",
                "Документация Markdown по полному имени или GUID",
                "query extension?",
            );
        }
        list
    }
    pub async fn call(&self, name: &str, args: Value) -> Result<Value> {
        self.call_limited(name, args, None).await
    }
    // Единая точка учёта для stdio и PIM, включая ошибки до отправки HTTP.
    pub async fn call_limited(
        &self,
        name: &str,
        args: Value,
        limit: Option<usize>,
    ) -> Result<Value> {
        let (base, source) = if self.bases.is_empty() {
            (self.label.as_str(), Some(self))
        } else {
            let key = args["base"].as_str().unwrap_or("");
            (
                if self.bases.contains_key(key) {
                    key
                } else {
                    "?"
                },
                self.bases.get(key),
            )
        };
        let pass = source
            .and_then(|s| s.online.as_ref())
            .map_or("", |c| c.password.as_str());
        let mut trace = diagnostics::Trace::begin(&self.journal, base, name, &args, pass);
        let result = self.execute(name, args, &mut trace).await.and_then(|v| {
            if limit.is_some_and(|n| v.to_string().len() > n) {
                return Err("Ответ 1С превышает лимит клиента. Уточните отбор".into());
            }
            Ok(v)
        });
        trace.finish(&result);
        result
    }
    async fn execute(
        &self,
        name: &str,
        mut args: Value,
        trace: &mut diagnostics::Trace<'_>,
    ) -> Result<Value> {
        if !self.bases.is_empty() {
            let base = args
                .as_object_mut()
                .and_then(|a| a.remove("base"))
                .ok_or("Укажите base")?;
            let selected = base
                .as_str()
                .and_then(|key| self.bases.get(key))
                .ok_or("Неизвестная база")?;
            if name == "compare_configurations" {
                let left = selected.dump.as_ref().ok_or("Нет выгрузки")?;
                let other = args["other"].as_str().ok_or("Укажите other")?;
                if other == base.as_str().unwrap() {
                    return Err("Укажите другую базу".into());
                }
                let right = self
                    .bases
                    .get(other)
                    .and_then(|b| b.dump.as_ref())
                    .ok_or("Нет второй выгрузки")?;
                if args
                    .as_object()
                    .unwrap()
                    .iter()
                    .any(|(k, v)| match k.as_str() {
                        "other" | "extension" => !v.is_string(),
                        "query" => v.as_str().is_none_or(|q| q.trim().is_empty()),
                        "offset" => !v.is_u64(),
                        "limit" => !(1..=1000).contains(&v.as_u64().unwrap_or(0)),
                        _ => true,
                    })
                {
                    return Err("Неверные параметры сравнения".into());
                }
                trace.source("XML");
                let mut comparison = left.compare(right, &args)?;
                if args.get("query").is_some() {
                    let mut focus = args.clone();
                    focus.as_object_mut().unwrap().remove("other");
                    for (source, dump) in [("base", left), ("other", right)] {
                        comparison["impact"][source] = dump
                            .call("impact_analysis", &focus)
                            .unwrap_or_else(|error| json!({"error":error}));
                    }
                }
                return Ok(comparison);
            }
            return Box::pin(selected.execute(name, args, trace)).await;
        }
        let tool = self
            .tools()
            .into_iter()
            .find(|t| t["name"] == name)
            .ok_or("Инструмент недоступен")?;
        let schema = &tool["inputSchema"];
        for key in schema["required"].as_array().unwrap() {
            let item = &args[key.as_str().unwrap()];
            if item.is_null() || item.as_str().is_some_and(|s| s.trim().is_empty()) {
                return Err(format!("Укажите {key}"));
            }
        }
        for (k, v) in args.as_object().ok_or("Ожидается объект параметров")?
        {
            let spec = schema["properties"]
                .get(k)
                .ok_or_else(|| format!("Неизвестный параметр {k}"))?;
            if v.as_str().is_some_and(|s| s.trim().is_empty())
                && matches!(
                    k.as_str(),
                    "path"
                        | "module"
                        | "category"
                        | "namespace"
                        | "table"
                        | "field"
                        | "role"
                        | "object"
                        | "object_type"
                        | "name"
                        | "extension"
                        | "form_name"
                        | "query"
                )
            {
                return Err(format!("Укажите непустой {k}"));
            }
            let valid = match spec["type"].as_str() {
                Some("integer") => v.as_u64().is_some_and(|n| {
                    n >= spec["minimum"].as_u64().unwrap_or_default()
                        && spec["maximum"].as_u64().is_none_or(|max| n <= max)
                }),
                Some("boolean") => v.is_boolean(),
                Some("string") => v.is_string(),
                Some("object") => v.is_object(),
                Some("array") if k == "steps" => v
                    .as_array()
                    .is_some_and(|s| (1..=16).contains(&s.len()) && s.iter().all(Value::is_object)),
                Some("array") if k == "result_indices" => v
                    .as_array()
                    .is_some_and(|ids| ids.iter().all(Value::is_u64)),
                Some("array") => v
                    .as_array()
                    .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string)),
                _ => false,
            };
            if !valid {
                let expected = match spec["type"].as_str() {
                    Some("integer") => format!(
                        "целое от {}{}",
                        spec["minimum"],
                        spec["maximum"]
                            .as_u64()
                            .map(|n| format!(" до {n}"))
                            .unwrap_or_default()
                    ),
                    Some("string") => "строка".into(),
                    Some("boolean") => "true или false".into(),
                    Some("object") => "объект".into(),
                    _ => format!("массив по схеме {spec}"),
                };
                return Err(format!("{k}: ожидается {expected}"));
            }
            if let Some(options) = spec["enum"].as_array()
                && !options.contains(v)
            {
                return Err(format!(
                    "{k}: недопустимое значение {v}, допустимы {}",
                    spec["enum"]
                ));
            }
        }
        if development::TOOLS.iter().any(|entry| entry.0 == name) {
            trace.source("local");
            return development::call(name, &args);
        }
        if name == "workflow_check" {
            let mut reports = json!({});
            for (step, params) in workflow::plan(&args)? {
                let result = Box::pin(self.execute(step, params, trace))
                    .await
                    .map_err(|e| format!("{step}: {e}"))?;
                reports[step] = result;
            }
            return Ok(json!({"mode":args["mode"],"reports":reports}));
        }
        if name.starts_with("analysis_") {
            trace.source("XML");
            let sessions = &self.dump.as_ref().ok_or("Нет выгрузки")?.4;
            if name != "analysis_batch" {
                return sessions.control(name, &args);
            }
            let mut rows = vec![];
            let mut size = 0;
            sessions.check(&args)?;
            for step in args["steps"].as_array().unwrap() {
                let tool = step["name"].as_str().ok_or("Нужно имя операции")?;
                if !sessions::allowed(tool) {
                    return Err(format!("{tool}: Только локальный анализ"));
                }
                let params = step.get("arguments").cloned().unwrap_or(json!({}));
                let value = Box::pin(self.execute(tool, params, trace))
                    .await
                    .map_err(|e| format!("{tool}: {e}"))?;
                size += value.to_string().len();
                if size > 4 * 1024 * 1024 {
                    return Err("Пакет больше 4 МиБ".into());
                }
                rows.push(json!({"name":tool,"result":value}))
            }
            return sessions.append(&args, rows, size);
        }
        if matches!(name, "xml_validate" | "xml_patch") {
            trace.source("XML");
            return xml_tools::call(name, &args);
        }
        if name == "analyze_query" {
            trace.source("BSL");
            return Ok(insights::query(args["query"].as_str().unwrap()));
        }
        if name == "analyze_log" {
            trace.source("BSL");
            return insights::log(&args);
        }
        if insights::local(name) {
            trace.source("XML");
            return self.dump.as_ref().ok_or("Нет выгрузки")?.call(name, &args);
        }
        if matches!(name, "benchmark_query" | "compare_query_results") {
            let mut params = args.clone();
            let other = params.as_object_mut().unwrap().remove("other");
            let start = std::time::Instant::now();
            let first = Box::pin(self.execute("execute_query", params.clone(), trace)).await?;
            let mut out = json!({"elapsed_ms":start.elapsed().as_millis(),"limit":args["limit"].as_u64().unwrap_or(100),"bytes":first.to_string().len(),"row_count":first["rows"].as_array().map(Vec::len)});
            if let Some(q) = other {
                params["query"] = q;
                let start = std::time::Instant::now();
                let second = Box::pin(self.execute("execute_query", params, trace)).await?;
                out["other_ms"] = json!(start.elapsed().as_millis());
                if let (Some(x), Some(y)) = (first["rows"].as_array(), second["rows"].as_array()) {
                    out["equal_rows"] = json!(x == y);
                    out["other_row_count"] = json!(y.len());
                    out["first_difference"] = json!(
                        x.iter()
                            .zip(y)
                            .position(|(a, b)| a != b)
                            .or_else(|| (x.len() != y.len()).then_some(x.len().min(y.len())))
                    );
                }
                out["equal_responses"] = json!(first == second);
                out["scope"] = json!("returned_page_in_order");
            }
            return Ok(out);
        }
        if name.starts_with("memory_") {
            trace.source("memory");
            return self
                .memory
                .as_ref()
                .ok_or("Память отключена")?
                .call(name, &args);
        }
        metadata::normalize(&mut args);
        if matches!(name, "platform_help" | "check_bsl") {
            trace.source("BSL");
            return if name == "platform_help" {
                Ok(platform::book()?.lookup(&args))
            } else {
                analysis::check(&args)
            };
        }
        if matches!(name, "form_patterns" | "bsl_syntax_help") {
            trace.source("BSL");
            return reference::lookup(name, &args);
        }
        #[cfg(feature = "project")]
        if matches!(
            name,
            "help_add"
                | "register_schema"
                | "image_grid"
                | "external_init"
                | "external_read"
                | "external_edit"
        ) {
            trace.source("project");
            return self
                .project
                .as_ref()
                .ok_or("Нет проекта")?
                .call(name, &args);
        }
        if name == "environment_passport" {
            let config = Box::pin(self.execute("get_configuration_info", json!({}), trace)).await?;
            return Ok(
                json!({"configuration":config,"http":self.online.is_some(),"dump":self.dump.is_some()}),
            );
        }
        let scope = args["scope"].as_str().unwrap_or("auto");
        if !matches!(scope, "auto" | "base" | "live") {
            return Err("Допустимы scope auto, base или live".into());
        }
        if scope == "live" && (self.online.is_none() || args.get("extension").is_some()) {
            return Err("Для live нужно подключение без фильтра XML".into());
        }
        let local = scope == "base"
            || args.get("extension").is_some() && name != "live_extensions"
            || name == "list_extensions"
            || name == "method_calls"
            || name == "validate_query_offline"
            || matches!(
                name,
                "metadata_summary"
                    | "find_event_subscriptions"
                    | "search_code"
                    | "reload_dump"
                    | "index_status"
                    | "find_object"
                    | "read_module"
                    | "object_dossier"
                    | "role_rights"
                    | "object_markdown"
            )
            || self.dump.is_some()
                && (name == "get_form_structure"
                    || name == "get_object_structure" && args["object_type"] == "Subsystem");
        let value = if let Some(c) = &self.online
            && !local
        {
            c.call(name, &mut args, trace).await?
        } else {
            trace.source("XML");
            self.dump
                .as_ref()
                .ok_or("Нет выгрузки")?
                .call(name, &args)?
        };
        match name {
            "metadata_summary" | "get_object_structure" => {
                metadata::section(metadata::page(value, &args)?, &args)
            }
            "get_form_structure" => metadata::section(value, &args),
            "get_metadata_tree" => tree(value, args["filter"].as_str().unwrap_or("")),
            "analyze_subsystems" => {
                let items = subsystems(&value, &args)?;
                if args["details"] == true || args.get("scope").is_some() {
                    let http = self.online.is_some() && !local;
                    return Ok(
                        json!({"source":if http{"live"}else{"xml"},"scope":if http{"with_extensions"}else if args.get("extension").is_some(){"extension"}else{"base"},"items":items}),
                    );
                }
                Ok(items)
            }
            _ => Ok(value),
        }
    }
}
fn tree(mut v: Value, filter: &str) -> Result<Value> {
    let map = v.as_object_mut().ok_or("Нет дерева метаданных")?;
    if !filter.is_empty() {
        if let Some(v) = map.remove(filter) {
            return Ok(v);
        }
        let mut found = map
            .iter()
            .filter(|(k, _)| metadata::kind(k) == metadata::kind(filter));
        let (_, v) = found.next().ok_or("Категория не найдена")?;
        if found.next().is_some() {
            return Err("Уточните ключ категории".into());
        }
        return Ok(v.clone());
    }
    for items in map.values_mut() {
        if let Some(a) = items.as_array() {
            *items = json!(a.len())
        }
    }
    Ok(v)
}

// Сопоставляем полные имена, чтобы одноимённые документы и справочники не смешивались.
fn subsystems(v: &Value, args: &Value) -> Result<Value> {
    use std::collections::BTreeMap;
    // Сервис выдаёт русские имена, выгрузка — английские. Сравнение всегда по техническому виду.
    fn canonical(x: &str) -> String {
        x.split_once('.').map_or_else(
            || x.to_owned(),
            |(k, n)| format!("{}.{n}", metadata::kind(k)),
        )
    }
    fn walk(v: &Value, index: &mut BTreeMap<String, Vec<String>>) {
        for s in v["subsystems"].as_array().into_iter().flatten() {
            for x in s["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                index.entry(canonical(x)).or_default().push(
                    s["fullName"]
                        .as_str()
                        .or(s["name"].as_str())
                        .unwrap_or_default()
                        .trim_start_matches("Подсистема.")
                        .trim_start_matches("Subsystem.")
                        .replace(".Подсистема.", ".")
                        .replace(".Subsystem.", "."),
                )
            }
            walk(s, index)
        }
    }
    let mut index = BTreeMap::new();
    for x in v["allObjects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        index.insert(canonical(x), vec![]);
    }
    walk(v, &mut index);
    let kind = metadata::kind(args["object_type"].as_str().unwrap_or(""));
    index.retain(|k, _| kind.is_empty() || k.split('.').next() == Some(kind));
    match args["action"].as_str() {
        Some("containing") => {
            let object = args["object"].as_str().ok_or("Укажите object")?;
            let key = canonical(object);
            let items = index
                .get(&key)
                .ok_or_else(|| format!("Объект не найден: {object}"))?;
            Ok(json!(items))
        }
        Some("orphans") => {
            // В сопоставимом составе исключаем сами контейнеры и языки.
            // Явный фильтр вида оставляет возможность исследовать их отдельно.
            index.retain(|key, a| {
                a.is_empty()
                    && (args["scope"] != "base"
                        || !kind.is_empty()
                        || !(key.starts_with("Subsystem.") || key.starts_with("Language.")))
            });
            Ok(json!(index.keys().collect::<Vec<_>>()))
        }
        Some("intersections") => {
            index.retain(|_, a| {
                if args["cross_branch_only"] != true {
                    return a.len() > 1;
                }
                a.iter()
                    .filter_map(|s| {
                        s.strip_prefix("Subsystem.")
                            .or_else(|| s.strip_prefix("Подсистема."))
                            .unwrap_or(s)
                            .split('.')
                            .next()
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    > 1
            });
            Ok(json!(index))
        }
        _ => Err("Неизвестное действие".into()),
    }
}
