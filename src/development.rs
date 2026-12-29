use crate::{
    analysis::{tokens, w},
    *,
};

pub const TOOLS: &[(&str, &str, &str)] = &[
    (
        "generate_bsl",
        "Шаблон BSL. mode procedure, function или query. name — идентификатор, fields — имена параметров, для query нужен query",
        "mode name fields? query?",
    ),
    (
        "generate_print_form",
        "Каркас BSL для макета с областями Шапка и Строка. name — имя макета, fields — параметры строки",
        "name fields",
    ),
    (
        "async_convert",
        "Предпросмотр перевода одного метода BSL на Асинх и Ждать для Вопрос и Предупреждение",
        "code",
    ),
    (
        "optimize_query",
        "Диагностика запроса без исполнения, строки и рекомендации. context=loop для вызова в цикле",
        "query context?",
    ),
    (
        "managed_form_edit",
        "Предпросмотр Form.xml. name элемента, field простого свойства, mode set/add/remove, expected и replacement",
        "content name field mode element? expected? replacement?",
    ),
    (
        "ordinary_form_info",
        "Структура Form.bin в base64. Предпросмотр текстовых записей form и module",
        "content",
    ),
    (
        "ordinary_form_edit",
        "Замена одной уникальной строки в кавычках записи form без изменения размера UTF-8. Возвращает base64",
        "content expected replacement",
    ),
];

fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

pub fn call(name: &str, a: &Value) -> Result<Value> {
    let s = |k: &str| a[k].as_str().unwrap_or_default();
    match name {
        "managed_form_edit" => return form(a),
        "ordinary_form_info" | "ordinary_form_edit" => return crate::ordinary::call(name, a),
        "async_convert" => return convert(s("code")),
        "optimize_query" => return Ok(optimize(s("query"), s("context"))),
        _ => (),
    }
    let id = s("name");
    let fields: Vec<_> = a["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| x.as_str().unwrap())
        .collect();
    let mut seen = std::collections::HashSet::new();
    if !ident(id)
        || fields
            .iter()
            .any(|f| !ident(f) || !seen.insert(f.to_lowercase()))
    {
        return Err("Проверьте имя и уникальность параметров".into());
    }
    let args = fields.join(", ");
    let code = if name == "generate_print_form" {
        let lines = fields
            .iter()
            .map(|f| format!("        Область.Параметры.{f} = ДанныеСтроки.{f};"))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "Функция Печать(Строки) Экспорт\n    Макет = ПолучитьМакет(\"{id}\");\n    Документ = Новый ТабличныйДокумент;\n    Документ.Вывести(Макет.ПолучитьОбласть(\"Шапка\"));\n    Для Каждого ДанныеСтроки Из Строки Цикл\n        Область = Макет.ПолучитьОбласть(\"Строка\");\n{lines}\n        Документ.Вывести(Область);\n    КонецЦикла;\n    Возврат Документ;\nКонецФункции"
        )
    } else {
        match s("mode") {
            "procedure" => {
                format!("Процедура {id}({args}) Экспорт\n    // Реализация\nКонецПроцедуры")
            }
            "function" => {
                format!("Функция {id}({args}) Экспорт\n    Возврат Неопределено;\nКонецФункции")
            }
            "query" if !s("query").trim().is_empty() => {
                let q = s("query")
                    .replace('"', "\"\"")
                    .replace("\r\n", "\n")
                    .replace(['\n', '\r'], "\n    |");
                let lines = fields
                    .iter()
                    .map(|p| format!("    Запрос.УстановитьПараметр(\"{p}\", {p});"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "Функция {id}({args}) Экспорт\n    Запрос = Новый Запрос;\n    Запрос.Текст = \"{q}\";\n{lines}\n    Возврат Запрос.Выполнить().Выгрузить();\nКонецФункции"
                )
            }
            _ => return Err("Укажите procedure, function или query с текстом запроса".into()),
        }
    };
    Ok(json!({"code":code,"preview":true}))
}

fn convert(code: &str) -> Result<Value> {
    let t = tokens(code);
    let declarations: Vec<_> = t
        .iter()
        .filter(|x| analysis::declaration(&x.word))
        .collect();
    if declarations.len() != 1 || !matches!(declarations[0].word.as_str(), "процедура" | "функция")
    {
        return Err("Нужен один метод на русском языке".into());
    }
    let mut changes = vec![];
    for (i, x) in t.iter().enumerate() {
        if !analysis::call(&t, i) || i > 0 && matches!(w(&t, i - 1), "." | "ждать") {
            continue;
        }
        let new = match x.word.as_str() {
            "вопрос" => "Ждать ВопросАсинх",
            "предупреждение" => "Ждать ПредупреждениеАсинх",
            _ => continue,
        };
        if x.pos < declarations[0].pos {
            return Err("Вызов вне метода".into());
        }
        changes.push((x, new))
    }
    let mut out = code.to_owned();
    for (x, new) in changes.iter().rev() {
        out.replace_range(x.pos..x.end, new)
    }
    if !changes.is_empty() && !t.iter().any(|x| x.word == "асинх") {
        out.insert_str(declarations[0].pos, "Асинх ")
    }
    Ok(
        json!({"code":out,"changes":changes.len(),"preview":true,"review":"Проверьте контекст клиента, параметры и вызывающие методы"}),
    )
}

fn optimize(query: &str, context: &str) -> Value {
    let t = tokens(query);
    let mut warnings = vec![];
    let mut push = |line, rule: &str, hint: &str| {
        if warnings.len() < 100 {
            warnings.push(json!({"line":line,"rule":rule,"hint":hint}))
        }
    };
    if context == "loop" {
        push(
            1,
            "loop",
            "Проверьте возможность пакетной выборки вне цикла",
        )
    }
    let mut filter = false;
    let mut limited = false;
    let mut ordered = false;
    for (i, x) in t.iter().enumerate() {
        let next = w(&t, i + 1);
        let prev = if i == 0 { "" } else { w(&t, i - 1) };
        let mut warn = |r, h| push(x.line, r, h);
        match x.word.as_str() {
            "выбрать" | "select" => {
                filter = false;
                limited = false;
                ordered = false
            }
            "где" | "where" | "по" | "on" => filter = true,
            "упорядочить" | "order" => {
                ordered = true;
                filter = false
            }
            "первые" | "top" => limited = true,
            "различные" | "distinct" => warn(
                "distinct",
                "Проверьте источник дублей и кратность соединений",
            ),
            "*" if matches!(prev, "выбрать" | "select" | "." | "различные" | "distinct") => {
                warn("star", "Перечислите необходимые поля")
            }
            "объединить" | "union" if !matches!(next, "все" | "all") => {
                warn("union", "Если дубли допустимы, проверьте ОБЪЕДИНИТЬ ВСЕ")
            }
            "или" | "or" if filter => warn("or", "Сравните план с раздельными отборами"),
            "подобно" | "like" if next.starts_with("\"%") => {
                warn("wildcard", "Начальный % может исключить индексный поиск")
            }
            "в" | "in" if next == "(" && matches!(w(&t, i + 2), "выбрать" | "select") => {
                warn("subquery", "Сравните с индексированной временной таблицей")
            }
            "не" | "not" if matches!(next, "в" | "in") => {
                warn("not_in", "Проверьте NULL и план исключения")
            }
            "полное" | "full" if matches!(next, "соединение" | "join" | "внешнее" | "outer") => {
                warn("full_join", "Проверьте необходимость обеих сторон")
            }
            "представление" | "presentation" if next == "(" => {
                warn("presentation", "Проверьте стоимость представлений")
            }
            "ссылка" | "ref" if prev == "." && next == "." => {
                warn("ref", "Проверьте лишний переход через ссылку")
            }
            "остатки" | "обороты" | "остаткииобороты" if next == "(" && w(&t, i + 2) == ")" => {
                warn("virtual", "Уточните период и отборы виртуальной таблицы")
            }
            "год" | "месяц" | "началопериода" | "конецпериода" | "верх" | "естьnull"
                if filter && next == "(" =>
            {
                warn(
                    "filter_function",
                    "Проверьте возможность отбора по исходному полю",
                )
            }
            "для" if next == "изменения" => {
                warn("lock", "Проверьте границы блокировок и транзакции")
            }
            _ => (),
        }
        if (next.is_empty() || next == ";") && limited && !ordered {
            warn("top", "Задайте устойчивый порядок для ПЕРВЫЕ")
        }
    }
    json!({"analysis":insights::query(query),"candidates":warnings,"executed":false})
}

fn form(a: &Value) -> Result<Value> {
    let s = |k: &str| a[k].as_str().unwrap_or_default();
    let text = s("content");
    let doc = dump::parse(text)?;
    let root = doc.root_element();
    let field = s("field");
    if !root.has_tag_name("Form") || !ident(field) {
        return Err("Нужны Form и простое имя свойства".into());
    }
    let nodes: Vec<_> = root
        .descendants()
        .filter(|n| {
            n.is_element()
                && n.attribute("name") == Some(s("name"))
                && !n.ancestors().any(|p| p.has_tag_name("BaseForm"))
                && a.get("element").is_none_or(|v| v == n.tag_name().name())
        })
        .collect();
    let [node] = nodes.as_slice() else {
        return Err("Элемент не найден или неоднозначен, уточните element".into());
    };
    let children: Vec<_> = node.children().filter(|n| n.has_tag_name(field)).collect();
    let mut result = text.to_owned();
    let escaped = s("replacement")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let tag = format!("<{field}>{escaped}</{field}>");
    match (s("mode"), children.as_slice()) {
        ("add", []) if a["replacement"].is_string() => {
            let r = node.range();
            let at = text[r.clone()]
                .rfind("</")
                .ok_or("Нужен развёрнутый элемент")?;
            result.insert_str(r.start + at, &tag);
        }
        ("set" | "remove", [old])
            if old.children().all(|c| c.is_text())
                && a["expected"].as_str() == Some(old.text().unwrap_or("")) =>
        {
            if s("mode") == "remove" {
                result.replace_range(old.range(), "")
            } else if a["replacement"].is_string()
                && old.attributes().len() == 0
                && !text[old.range()].split('>').next().unwrap().contains(':')
            {
                result.replace_range(old.range(), &tag)
            } else {
                return Err("Нужно простое свойство без атрибутов и replacement".into());
            }
        }
        _ => return Err("Проверьте режим, наличие свойства и expected".into()),
    }
    let mut checked = xml_tools::call("xml_validate", &json!({"kind":"form","content":result}))?;
    checked["content"] = Value::String(result);
    Ok(checked)
}
