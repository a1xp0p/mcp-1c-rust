use crate::{
    analysis::{call, declaration, tokens, w},
    *,
};
use std::collections::{BTreeMap, BTreeSet};
pub const GLOBAL: &[(&str, &str, &str)] = &[
    (
        "analyze_query",
        "Таблицы, поля, параметры и предупреждения запроса",
        "query",
    ),
    (
        "analyze_log",
        "Сводка фрагмента технологического журнала по событиям, длительности и блокировкам",
        "content limit?",
    ),
];
pub const LOCAL: &[(&str, &str, &str)] = &[
    (
        "diagnostic_report",
        "Результаты bsl-analyzer из файла SARIF, выбранного оператором",
        "path? rule? offset? limit?",
    ),
    (
        "test_report",
        "Итоги YAxUnit из файла JUnit, выбранного оператором",
        "mode? offset? limit?",
    ),
    (
        "analyze_flow",
        "Переходы, выходы, кандидаты недостижимого кода и пустые исключения",
        "path query extension? offset? limit?",
    ),
    (
        "find_call_path",
        "Цепочка статических вызовов между методами Модуль.Метод",
        "from to extension?",
    ),
    (
        "find_dead_code",
        "Методы без явных входящих вызовов, кандидаты для проверки",
        "extension? offset? limit?",
    ),
    (
        "find_data_path",
        "Цепочка ссылок XML по полным именам объектов",
        "from to extension?",
    ),
    (
        "impact_analysis",
        "Зависимости объекта и кандидаты в коде, формах и правах",
        "query field? extension? offset? limit?",
    ),
    (
        "find_references",
        "Ссылки на идентификатор в XML и BSL",
        "query extension? offset? limit?",
    ),
    (
        "get_form_handlers",
        "Обработчики событий и команды по пути к Form.xml",
        "path extension?",
    ),
    (
        "extract_queries",
        "Строковые запросы модуля, фильтр по таблице или полю",
        "path? table? field? extension? offset? limit?",
    ),
    (
        "get_method_structure",
        "Блоки, вызовы и строки метода",
        "path query extension? offset? limit?",
    ),
    (
        "find_calls_in_loop",
        "Вызовы внутри циклов модуля",
        "path extension? offset? limit?",
    ),
    (
        "code_metrics",
        "Размер, ветвления и вложенность методов",
        "path extension? offset? limit?",
    ),
    (
        "analyze_bsl",
        "Диагностика модуля и потенциально дорогие операции",
        "path extension? offset? limit?",
    ),
    (
        "find_usages",
        "Упоминания идентификатора без строк и комментариев",
        "query path? extension? offset? limit?",
    ),
    (
        "go_to_definition",
        "Объявления процедур и функций по снимку. stale=true при изменении файла. Для новых методов обновите индекс или задайте path",
        "query path? extension? offset? limit?",
    ),
    (
        "rename_preview",
        "Кандидаты переименования без записи",
        "query replacement path extension? offset? limit?",
    ),
    (
        "infer_type",
        "Последнее явное присваивание до строки в методе",
        "path query line extension?",
    ),
    (
        "git_history",
        "История индексированного модуля",
        "path extension? offset? limit?",
    ),
    (
        "git_blame",
        "Авторство строк модуля",
        "path extension? offset? limit?",
    ),
    (
        "compare_modules",
        "Построчное сравнение модулей",
        "path other extension? offset? limit?",
    ),
    (
        "review_changes",
        "Изменённые строки модуля относительно HEAD",
        "path extension? offset? limit?",
    ),
    (
        "compare_metadata",
        "Различия двух объектов по именам",
        "query other extension? offset? limit?",
    ),
    (
        "compare_configurations",
        "Сравнение выгрузок двух настроенных баз по метаданным и BSL",
        "other query? extension? offset? limit?",
    ),
    (
        "compare_extensions",
        "Сравнение расширения с основой или вторым расширением",
        "extension other? offset? limit?",
    ),
    (
        "index_refresh",
        "Запустить обновление индекса в фоне или проверить статус",
        "mode",
    ),
    ("analysis_start", "Открыть временную сессию чтения", ""),
    (
        "analysis_batch",
        "Выполнить локальные операции в сессии",
        "session steps",
    ),
    (
        "analysis_result",
        "Страница результатов сессии",
        "session offset? limit? detail? fields? max_chars?",
    ),
    ("analysis_end", "Удалить результаты сессии", "session"),
];
pub fn local(name: &str) -> bool {
    LOCAL.iter().any(|t| t.0 == name)
}
pub fn page(rows: Vec<Value>, a: &Value) -> Value {
    let offset = a["offset"].as_u64().unwrap_or(0) as usize;
    let limit = a["limit"].as_u64().unwrap_or(50) as usize;
    let total = rows.len();
    let rows: Vec<_> = rows.into_iter().skip(offset).take(limit).collect();
    json!({"total":total,"offset":offset,"rows":rows})
}
pub fn query(text: &str) -> Value {
    let t = tokens(text);
    let (mut tables, mut fields, mut parameters, mut warnings, mut temporary) = (
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    for (i, x) in t.iter().enumerate() {
        let k = x.word.as_str();
        let next = w(&t, i + 1);
        if matches!(
            k,
            "из" | "from" | "соединение" | "join" | "поместить" | "into"
        ) && next != "("
            && !next.is_empty()
        {
            let mut name = next.to_owned();
            let mut j = i + 2;
            while w(&t, j) == "." {
                name.push('.');
                name.push_str(w(&t, j + 1));
                j += 2
            }
            if matches!(k, "поместить" | "into") {
                temporary.insert(name);
            } else {
                tables.insert(name);
            }
            if matches!(w(&t, j), "(") && w(&t, j + 1) == ")" {
                warnings.insert("Проверьте отбор виртуальной таблицы");
            }
        } else if k == "&" && !next.is_empty() {
            parameters.insert(next);
        } else if next == "."
            && i > 0
            && !matches!(w(&t, i - 1), "из" | "from" | "соединение" | "join")
        {
            fields.insert(format!("{k}.{}", w(&t, i + 2)));
        } else if matches!(k, "выбрать" | "select") && next == "*" {
            warnings.insert("Уточните список полей");
        }
    }
    json!({"tables":tables,"temporary":temporary,"fields":fields,"parameters":parameters,"warnings":warnings,"analysis":"lexical"})
}
pub fn log(a: &Value) -> Result<Value> {
    let re = regex::Regex::new(r"(?m)^\u{feff}?\d{2}:\d{2}\.\d+-(\d+),([^,\r\n]+),").unwrap();
    let mut events: BTreeMap<&str, (u64, u64, u64)> = BTreeMap::new();
    for c in re.captures_iter(a["content"].as_str().unwrap()) {
        let d = c[1].parse::<u64>().map_err(|_| "Неверная длительность")?;
        let e = events.entry(c.get(2).unwrap().as_str()).or_default();
        e.0 += 1;
        e.1 = e.1.saturating_add(d);
        e.2 = e.2.max(d);
    }
    let mut rows:Vec<_>=events.into_iter().map(|(event,(count,total,max))|json!({"event":event,"count":count,"duration_total":total,"duration_max":max,"locking":matches!(event,"TLOCK"|"TDEADLOCK"|"TTIMEOUT")})).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r["duration_total"].as_u64()));
    Ok(page(rows, a))
}
fn original<'a>(s: &'a str, t: &[analysis::Token], i: usize) -> &'a str {
    t.get(i).map_or("", |x| &s[x.pos..x.end])
}
fn table_key(name: &str) -> String {
    let (kind, rest) = name.split_once('.').unwrap_or((name, ""));
    if rest.is_empty() {
        return name.to_lowercase();
    }
    format!("{}.{rest}", metadata::kind(kind)).to_lowercase()
}
pub fn module(name: &str, a: &Value, path: &str, data: &str) -> Result<Vec<Value>> {
    let t = tokens(data);
    let mut rows = vec![];
    let q = a["query"].as_str().unwrap_or("").to_lowercase();
    let mut method = "";
    let mut start = 0;
    let mut loops = 0usize;
    let mut depth = 0usize;
    let mut maximum = 0;
    let mut branches = 0;
    let mut terminal = false;
    let mut after_exit = false;
    let mut ty = Value::Null;
    let line = a["line"].as_u64().unwrap_or(0) as usize;
    if name == "rename_preview"
        && !regex::Regex::new(r"^[\p{L}_][\p{L}\d_]*$")
            .unwrap()
            .is_match(a["replacement"].as_str().unwrap())
    {
        return Err("Недопустимый идентификатор".into());
    }
    for (i, x) in t.iter().enumerate() {
        let k = x.word.as_str();
        let next = w(&t, i + 1);
        if name == "infer_type" && x.line > line {
            break;
        }
        if declaration(k) {
            method = original(data, &t, i + 1);
            start = x.line;
            loops = 0;
            depth = 0;
            maximum = 0;
            branches = 0;
            terminal = false;
            after_exit = false;
            ty = Value::Null;
            if name == "go_to_definition" && next == q {
                rows.push(json!({"path":path,"method":method,"line":start}))
            }
        }
        if matches!(
            k,
            "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction"
        ) {
            if name == "code_metrics" {
                rows.push(json!({"method":method,"line":start,"lines":x.line-start+1,"max_depth":maximum,"branches":branches}))
            }
            method = "";
            ty = Value::Null;
            continue;
        }
        if name == "extract_queries" && k.starts_with('"') && k.len() > 1 {
            let text = original(data, &t, i)
                .trim_matches('"')
                .replace("\"\"", "\"")
                .lines()
                .map(|s| s.trim_start().strip_prefix('|').unwrap_or(s))
                .collect::<Vec<_>>()
                .join("\n");
            if !matches!(
                w(&tokens(&text), 0),
                "выбрать" | "select" | "уничтожить" | "drop"
            ) {
                continue;
            }
            let info = query(&text);
            if a["table"].as_str().is_some_and(|s| {
                let wanted = table_key(s);
                !info["tables"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|v| {
                        let key = table_key(v);
                        key == wanted
                            || key
                                .strip_prefix(&wanted)
                                .is_some_and(|tail| tail.starts_with('.'))
                    })
            }) {
                continue;
            }
            if a["field"]
                .as_str()
                .is_some_and(|s| !tokens(&text).iter().any(|z| z.word == s.to_lowercase()))
            {
                continue;
            }
            rows.push(json!({"path":path,"line":x.line,"method":method,"text":text,"dependencies":info,"fragment":next=="+"||i>0&&w(&t,i-1)=="+"}))
        }
        if k == q && matches!(name, "find_usages" | "rename_preview") {
            let column = data[..x.pos].rsplit('\n').next().unwrap().chars().count() + 1;
            rows.push(json!({"path":path,"line":x.line,"column":column,"method":method,"name":original(data,&t,i),"replacement":a["replacement"],"confidence":"lexical"}))
        }
        if name == "infer_type"
            && k == q
            && next == "="
            && (i == 0
                || matches!(w(&t, i - 1), ";" | "тогда" | "then" | "цикл" | "do")
                || t[i - 1].line < x.line)
        {
            let v = w(&t, i + 2);
            let inferred = match v {
                "новый" | "new" => original(data, &t, i + 3),
                "истина" | "ложь" | "true" | "false" => "Булево",
                s if s.starts_with('"') => "Строка",
                s if s.parse::<f64>().is_ok() => "Число",
                _ => "",
            };
            ty = json!({"type":inferred,"line":x.line,"method":method,"confidence":"assignment"})
        }
        if name == "analyze_flow" && method.to_lowercase() == q {
            if after_exit {
                if !matches!(
                    k,
                    "иначе"
                        | "else"
                        | "иначеесли"
                        | "elsif"
                        | "исключение"
                        | "except"
                        | "конецесли"
                        | "endif"
                        | "конеццикла"
                        | "enddo"
                        | "конецпопытки"
                        | "endtry"
                        | "~"
                        | "#"
                ) {
                    rows.push(json!({"line":x.line,"kind":"possibly_unreachable","depth":depth}));
                }
                after_exit = false;
            }
            if matches!(k, "исключение" | "except") && matches!(next, "конецпопытки" | "endtry")
            {
                rows.push(json!({"line":x.line,"kind":"empty_except"}))
            }
            if matches!(
                k,
                "возврат"
                    | "return"
                    | "вызватьисключение"
                    | "raise"
                    | "прервать"
                    | "break"
                    | "продолжить"
                    | "continue"
                    | "перейти"
                    | "goto"
            ) {
                terminal = true;
                rows.push(json!({"line":x.line,"kind":"exit","token":k,"depth":depth}))
            }
            if k == ";" && terminal {
                after_exit = true;
                terminal = false
            }
        }
        let block = match k {
            "цикл" | "do" => {
                loops += 1;
                depth += 1;
                branches += 1;
                true
            }
            "если" | "if" | "попытка" | "try" => {
                depth += 1;
                branches += 1;
                true
            }
            "конеццикла" | "enddo" => {
                loops = loops.saturating_sub(1);
                depth = depth.saturating_sub(1);
                true
            }
            "конецесли" | "endif" | "конецпопытки" | "endtry" => {
                depth = depth.saturating_sub(1);
                true
            }
            "иначеесли" | "elsif" => {
                branches += 1;
                true
            }
            "иначе" | "else" | "исключение" | "except" | "возврат" | "return" => {
                true
            }
            _ => false,
        };
        maximum = maximum.max(depth);
        let is_call = call(&t, i);
        if name == "get_method_structure"
            && method.to_lowercase() == q
            && (block || is_call || declaration(k))
        {
            rows.push(
                json!({"line":x.line,"token":original(data,&t,i),"depth":depth,"call":is_call}),
            )
        }
        if is_call
            && loops > 0
            && (name == "find_calls_in_loop"
                || name == "analyze_bsl"
                    && matches!(
                        k,
                        "выполнить"
                            | "execute"
                            | "записать"
                            | "write"
                            | "получитьобъект"
                            | "getobject"
                    ))
        {
            rows.push(json!({"line":x.line,"method":method,"call":k,"loop_depth":loops,"kind":"loop_call"}))
        }
    }
    if name == "infer_type" {
        rows.push(ty)
    }
    if name == "analyze_bsl" {
        let report = analysis::check(&json!({"code":data}))?;
        if let Some(ds) = report["diagnostics"].as_array() {
            rows.extend(ds.iter().cloned())
        }
    }
    Ok(rows)
}
