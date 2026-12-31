use serde_json::{Value, json};

pub fn describe(tool: &str, props: &mut Value) {
    for (key, spec) in props.as_object_mut().unwrap() {
        let k = key.as_str();
        let options: &[&str] = match (tool, k) {
            ("form_patterns", "selection") => {
                &["document", "catalog", "list", "processing", "wizard", "all"]
            }
            ("search_code", "mode") => &["smart", "all_of", "exact", "regex", "fts"],
            ("search_code", "namespace") => &["base", "ext"],
            ("metadata_summary", "kind") => &["configuration", "object", "subsystem"],
            ("xml_validate" | "xml_patch", "kind") => &["form", "role", "skd", "meta", "cfe"],
            ("analyze_subsystems", "action") => &["containing", "intersections", "orphans"],
            ("analyze_subsystems", "scope") => &["auto", "base", "live"],
            ("workflow_check", "mode") => &["debug", "performance", "impact", "testing"],
            ("generate_bsl", "mode") => &["procedure", "function", "query"],
            ("managed_form_edit", "mode") => &["set", "add", "remove"],
            ("execute_bsl", "mode") => &["full", "eval"],
            ("index_refresh", "mode") => &["start", "status"],
            ("test_report", "mode") => &["all", "failed"],
            ("job_diagnose", "job_kind") => &["scheduled", "background"],
            _ => &[],
        };
        if !options.is_empty() {
            spec["enum"] = json!(options)
        }
        if spec.get("description").is_some() {
            continue;
        }
        let text = match (tool, k) {
            ("search_code", "mode") => {
                "По умолчанию smart. exact ищет текст, regex — регулярное выражение, fts требует SQLite, all_of ищет все terms."
            }
            ("search_code", "query") => {
                "Текст поиска или выражение regex. Для all_of вместо query задайте terms."
            }
            ("search_code", "path") => {
                "Файл BSL или папка относительно выгрузки, с конечным / или без него. Только exact, regex и fts."
            }
            ("search_code", "terms") => {
                spec["minItems"] = json!(2);
                spec["maxItems"] = json!(16);
                "Только all_of. От 2 до 16 разных строк без query."
            }
            (_, "extension") => "Ключ расширения из list_extensions.",
            (_, "category") => "Вид объекта, например Catalog или Справочник.",
            (_, "module") => {
                "Имя файла без .bsl или русский вид, например ObjectModule или МодульОбъекта."
            }
            (_, "namespace") => {
                "base для основной конфигурации, ext для расширений. Без фильтра обе области."
            }
            ("metadata_summary", "kind") => {
                "По умолчанию configuration. Для object нужны object_type и name, для subsystem — name."
            }
            ("analyze_subsystems", "action") => {
                "containing для object, intersections для пересечений, orphans для объектов вне подсистем."
            }
            (_, "object") => "Полное имя, например Catalog.Товары.",
            (_, "object_type") => "Технический вид объекта, например Catalog или Document.",
            (_, "object_name" | "name") => "Имя без префикса вида, не синоним.",
            (_, "form_name") => "Имя формы объекта.",
            (_, "scope") => {
                "Источник данных. auto выбирает автоматически, base читает выгрузку, live обращается к базе."
            }
            (_, "cross_branch_only") => "Учитывать только пересечения разных верхних ветвей.",
            (_, "details") => "Включить дополнительные сведения в ответ.",
            (_, "table") => {
                "Полное имя таблицы на русском или английском. Имя регистра включает его виртуальные таблицы."
            }
            (_, "field") => "Имя поля или свойства без префикса.",
            (_, "role") => "Имя роли. Без фильтра возвращаются все роли.",
            (_, "filter") => "Ключ категории метаданных.",
            ("go_to_definition", "path") => {
                "Путь BSL для чтения текущего файла. Без path поиск по снимку, после правок нужен index_refresh."
            }
            ("get_form_handlers", "path") => "Относительный путь к Form.xml.",
            ("xml_patch", "path") => "Полный путь XML от корневого элемента.",
            ("diagnostic_report", "path") => "Фильтр по пути файла в SARIF.",
            (_, "path") => "Относительный путь модуля BSL от корня выгрузки через /.",
            ("find_references", "query") => {
                "Имя или полное имя для буквального поиска по границам слов в XML и BSL."
            }
            ("find_usages" | "rename_preview", "query") => {
                "Один идентификатор BSL без квалификатора и регулярных выражений."
            }
            ("go_to_definition" | "get_method_structure" | "analyze_flow", "query") => {
                "Имя процедуры или функции без модуля и скобок."
            }
            ("method_calls", "query") => "Метод или Модуль.Метод.",
            ("infer_type", "query") => "Имя переменной.",
            ("find_object", "query") => "Имя, полное имя, синоним или GUID.",
            (
                "compare_metadata"
                | "impact_analysis"
                | "object_dossier"
                | "object_markdown"
                | "role_rights"
                | "compare_configurations",
                "query",
            ) => "Полное имя объекта метаданных, например Document.Заказ.",
            ("workflow_check", "query") => "Имя метода для debug или объект для impact.",
            ("bsl_syntax_help" | "platform_help" | "live_extensions", "query") => {
                "Искомое имя или текст."
            }
            (_, "query") => "Текст запроса 1С.",
            ("compare_modules", "other") => "Путь второго модуля BSL.",
            ("compare_extensions", "other") => {
                "Ключ второго расширения. Без него сравнение с основной конфигурацией."
            }
            ("compare_configurations", "other") => "Ключ второй базы с выгрузкой.",
            ("compare_query_results", "other") => "Текст второго запроса 1С.",
            (_, "other") => "Полное имя второго объекта.",
            ("find_call_path", "from" | "to") => "Метод в формате Модуль.Метод.",
            (_, "from" | "to") => "Полное имя объекта метаданных.",
            (_, "line") => "Номер строки начиная с 1.",
            (_, "session") => "Идентификатор из analysis_start.",
            (_, "steps") => "От 1 до 16 локальных шагов с name и arguments.",
            (_, "detail") => "brief для краткого результата.",
            (_, "max_chars") => "Максимальная длина результата в символах.",
            (_, "fields") => "Список имён полей или параметров.",
            (_, "rule") => "Идентификатор правила SARIF.",
            (_, "code") => "Исходный код BSL.",
            (_, "element") => "Вид добавляемого элемента формы.",
            (_, "expected") => "Ожидаемое исходное значение.",
            (_, "replacement") => "Новое значение для замены.",
            ("check_bsl", "context") => "Контекст BSL, client или server.",
            (_, "context") => "Укажите loop для вызова внутри цикла.",
            (_, "selection") => "Шаблон формы, например document или all.",
            ("ordinary_form_edit" | "ordinary_form_info", "content") => {
                "Содержимое Form.bin в base64."
            }
            ("workflow_check" | "analyze_log", "content") => "Фрагмент технологического журнала.",
            (_, "content") => "Исходный XML в виде строки.",
            ("index_refresh", "mode") => {
                "start запускает проверку файлов, status возвращает состояние."
            }
            ("test_report", "mode") => "По умолчанию все тесты. failed оставляет только ошибки.",
            (_, "mode") => "Режим выполнения операции.",
            (_, "kind") => "Вид проверяемого XML.",
            (_, x) if x == "offset" || x.ends_with("_offset") => {
                "Сколько первых элементов пропустить, по умолчанию 0."
            }
            (_, x) if x == "limit" || x.ends_with("_limit") => "Максимум элементов на странице.",
            _ => continue,
        };
        spec["description"] = json!(text);
    }
}
