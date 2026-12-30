use super::*;
// Сопоставление видов используется одинаково при HTTP-запросе и при чтении XML.
const TYPES: &[&str] = &[
    "Role Roles Роль Роли",
    "CommonCommand CommonCommands ОбщаяКоманда ОбщиеКоманды",
    "CommonPicture CommonPictures ОбщаяКартинка ОбщиеКартинки",
    "SessionParameter SessionParameters ПараметрСеанса ПараметрыСеанса",
    "Language Languages Язык Языки",
    "Catalog Catalogs Справочник Справочники",
    "HTTPService HTTPServices HTTPСервис HTTPСервисы",
    "WebService WebServices WebСервис WebСервисы",
    "CommonAttribute CommonAttributes ОбщийРеквизит ОбщиеРеквизиты",
    "ScheduledJob ScheduledJobs РегламентноеЗадание РегламентныеЗадания",
    "Document Documents Документ Документы",
    "Enum Enums Перечисление Перечисления",
    "Subsystem Subsystems Подсистема Подсистемы",
    "DataProcessor DataProcessors Обработка Обработки",
    "Report Reports Отчет Отчеты",
    "CommonModule CommonModules ОбщийМодуль ОбщиеМодули",
    "InformationRegister InformationRegisters РегистрСведений РегистрыСведений",
    "AccumulationRegister AccumulationRegisters РегистрНакопления РегистрыНакопления",
    "AccountingRegister AccountingRegisters РегистрБухгалтерии РегистрыБухгалтерии",
    "CalculationRegister CalculationRegisters РегистрРасчета РегистрыРасчета",
    "ChartOfAccounts ChartsOfAccounts ПланСчетов ПланыСчетов",
    "ChartOfCharacteristicTypes ChartsOfCharacteristicTypes ПланВидовХарактеристик ПланыВидовХарактеристик",
    "ChartOfCalculationTypes ChartsOfCalculationTypes ПланВидовРасчета ПланыВидовРасчета",
    "ExchangePlan ExchangePlans ПланОбмена ПланыОбмена",
    "BusinessProcess BusinessProcesses БизнесПроцесс БизнесПроцессы",
    "Task Tasks Задача Задачи",
    "DefinedType DefinedTypes ОпределяемыйТип ОпределяемыеТипы",
    "Constant Constants Константа Константы",
    "EventSubscription EventSubscriptions ПодпискаНаСобытие ПодпискиНаСобытия",
    "CommonForm CommonForms ОбщаяФорма ОбщиеФормы",
    "DocumentJournal DocumentJournals ЖурналДокументов ЖурналыДокументов",
];
pub fn kind(s: &str) -> &str {
    let k = s.replace(' ', "").to_lowercase().replace('ё', "е");
    static ALIASES: std::sync::LazyLock<std::collections::BTreeMap<String, &str>> =
        std::sync::LazyLock::new(|| {
            let mut aliases = std::collections::BTreeMap::new();
            for line in TYPES {
                let kind = line.split_whitespace().next().unwrap();
                for alias in line.split_whitespace() {
                    aliases.insert(alias.to_lowercase(), kind);
                }
            }
            aliases
        });
    ALIASES.get(&k).copied().unwrap_or(s)
}
pub fn normalize(a: &mut Value) {
    if let Some(t) = a["object_type"].as_str() {
        let k = kind(t).to_owned();
        for key in ["name", "object_name"] {
            if let Some((prefix, rest)) = a[key].as_str().and_then(|s| s.split_once('.'))
                && kind(prefix) == k
            {
                a[key] = json!(rest)
            }
        }
        a["object_type"] = json!(k);
    }
    if let Some((prefix, rest)) = a["object"].as_str().and_then(|s| s.split_once('.')) {
        a["object"] = json!(format!("{}.{rest}", kind(prefix)))
    }
}
pub fn page(mut obj: Value, a: &Value) -> Result<Value> {
    let offset = a["subsystem_content_offset"].as_u64().unwrap_or(0) as usize;
    let limit = a["subsystem_content_limit"].as_u64().unwrap_or(50) as usize;
    if offset == 0
        && a.get("subsystem_content_offset").is_none()
        && a.get("subsystem_content_limit").is_none()
    {
        return Ok(obj);
    }
    if limit > 500 {
        return Err("Страница содержит не более 500 элементов".into());
    }
    let items = obj["content"]
        .as_array()
        .ok_or("У объекта нет состава подсистемы")?;
    let total = items.len();
    let start = offset.min(total);
    obj["content"] = json!(&items[start..(start + limit).min(total)]);
    obj["subsystem_content_total"] = json!(total);
    obj["subsystem_content_offset"] = json!(offset);
    Ok(obj)
}

// Даже у большой формы модель может запросить отдельную страницу элементов.
// Заголовок и источник сохраняем, чтобы одинаковые формы не спутать при продолжении.
pub fn section(mut value: Value, args: &Value) -> Result<Value> {
    let Some(key) = args["section"].as_str() else {
        if args.get("offset").is_some() || args.get("limit").is_some() {
            return Err("Укажите section для разбивки на страницы".into());
        }
        return Ok(value);
    };
    if let Some(forms) = value.as_array_mut() {
        for f in forms {
            *f = section(f.take(), args)?
        }
        return Ok(value);
    }
    let mut out = json!({});
    for field in ["form", "object", "extension", "path", "sha256"] {
        if let Some(v) = value.get_mut(field) {
            out[field] = v.take()
        }
    }
    let source = value
        .as_object_mut()
        .and_then(|v| v.remove(key))
        .ok_or("Нет такого раздела в структуре")?;
    if let Value::Array(rows) = source {
        let offset = args["offset"].as_u64().unwrap_or(0) as usize;
        let limit = args["limit"].as_u64().unwrap_or(50) as usize;
        out["total"] = json!(rows.len());
        out["offset"] = json!(offset);
        out[key] = Value::Array(rows.into_iter().skip(offset).take(limit).collect());
    } else {
        out[key] = source
    }
    Ok(out)
}
