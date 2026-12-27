use super::*;
// Сопоставление видов используется одинаково при HTTP-запросе и при чтении XML.
const TYPES: &[&str] = &[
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
    TYPES
        .iter()
        .find(|line| line.split_whitespace().any(|a| a.to_lowercase() == k))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or(s)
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
