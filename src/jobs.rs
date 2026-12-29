use super::*;
pub const EXEC: &[(&str, &str, &str)] = &[
    (
        "execute_bsl",
        "Выполнить произвольный BSL в 1С. Возможна запись. Только по прямому поручению. mode full или eval. Таймаут не отменяет операцию",
        "code mode confirm timeout?",
    ),
    (
        "list_background_jobs",
        "Доступные фоновые задания в контексте 1С",
        "limit?",
    ),
    (
        "list_scheduled_jobs",
        "Регламентные задания в контексте 1С",
        "limit?",
    ),
    (
        "get_background_job",
        "Найти фоновое задание по UUID",
        "job_id",
    ),
    (
        "job_history",
        "История фоновых запусков регламентного задания по UUID",
        "job_id limit?",
    ),
    (
        "job_run",
        "Запросить ручной запуск включённого регламентного задания по UUID через БСП. Требуется явное подтверждение",
        "job_id confirm",
    ),
    (
        "job_cancel",
        "Запросить отмену активного фонового задания по UUID. Требуется явное подтверждение",
        "job_id confirm",
    ),
];
pub fn execution(name: &str) -> bool {
    EXEC.iter().any(|e| e.0 == name)
}

fn id(a: &Value) -> Result<String> {
    let uuid = uuid::Uuid::parse_str(a["job_id"].as_str().unwrap_or_default())
        .map_err(|_| "Нужен UUID задания")?;
    if uuid.is_nil() {
        return Err("Пустой UUID задания".into());
    }
    Ok(uuid.to_string())
}

pub fn diagnose(a: &mut Value) -> Result<()> {
    let date = regex::Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$").unwrap();
    let from = a["start_date"].as_str().unwrap_or_default();
    let to = a["end_date"].as_str().unwrap_or_default();
    if !matches!(a["job_kind"].as_str(), Some("background" | "scheduled"))
        || !date.is_match(from)
        || !date.is_match(to)
        || from >= to
    {
        return Err("Проверьте job_kind и интервал ГГГГ-ММ-ДДTчч:мм:сс".into());
    }
    a["job_id"] = json!(id(a)?);
    a["contract_version"] = json!("JOB-DIAG-1");
    a["request_id"] = json!(uuid::Uuid::new_v4().to_string());
    Ok(())
}

pub fn prepare(name: &str, a: &Value) -> Result<Value> {
    if matches!(name, "execute_bsl" | "job_run" | "job_cancel") && a["confirm"] != true {
        return Err("Нужно явное подтверждение confirm=true".into());
    }
    let timeout = a["timeout"].as_u64().unwrap_or(30);
    let mut mode = "full";
    let limit = a["limit"].as_u64().unwrap_or(50);
    let mut code = String::new();
    if a.get("job_id").is_some() {
        let manager = if matches!(name, "job_run" | "job_history") {
            "РегламентныеЗадания"
        } else {
            "ФоновыеЗадания"
        };
        code = format!(
            "Задание = {manager}.НайтиПоУникальномуИдентификатору(Новый УникальныйИдентификатор(\"{}\"));\nЕсли Задание = Неопределено Тогда Сообщить(\"job_missing\"); Иначе\n",
            id(a)?
        );
    }
    match name {
        "execute_bsl"=>{
            mode=a["mode"].as_str().unwrap_or_default();
            if !matches!(mode,"eval"|"full"){return Err("Укажите eval или full".into())}
            code=a["code"].as_str().unwrap_or_default().into();
            if code.trim().is_empty()||code.len()>65536{return Err("Код должен занимать от 1 до 65536 байт".into())}
        }
        "job_cancel"=>code.push_str(r#"Если Задание.Состояние <> СостояниеФоновогоЗадания.Активно Тогда
Сообщить("job_inactive:" + Строка(Задание.Состояние));
Иначе
Задание.Отменить();
Сообщить("cancel_requested");
КонецЕсли;"#),
        "job_run"=>code.push_str(r#"Если Не Задание.Использование Тогда Сообщить("job_disabled"); Иначе
Запуск = РегламентныеЗаданияСлужебный.ВыполнитьРегламентноеЗаданиеВручную(Задание);
Если Запуск.ЗапускВыполнен Тогда Сообщить(Запуск.ИдентификаторФоновогоЗадания); Иначе Сообщить("not_started"); КонецЕсли;
КонецЕсли;"#),
        "get_background_job"|"job_history"|"list_scheduled_jobs"|"list_background_jobs"=>{
            let source=match name{
                "list_scheduled_jobs"=>"РегламентныеЗадания.ПолучитьРегламентныеЗадания()",
                "job_history"=>{
                    code.push_str(r#"История = Новый ТаблицаЗначений;
История.Колонки.Добавить("Начало");
История.Колонки.Добавить("Запуск");
КлючЗадания = Строка(Задание.УникальныйИдентификатор);
Для Каждого Фон Из ФоновыеЗадания.ПолучитьФоновыеЗадания(Новый Структура("РегламентноеЗадание", Задание)) Цикл
    СтрокаИстории = История.Добавить();
    СтрокаИстории.Начало = Фон.Начало;
    СтрокаИстории.Запуск = Фон;
КонецЦикла;
Для Каждого Фон Из ФоновыеЗадания.ПолучитьФоновыеЗадания(Новый Структура("Ключ", КлючЗадания)) Цикл
    Если Фон.РегламентноеЗадание = Неопределено И Фон.ИмяМетода = Задание.Метаданные.ИмяМетода Тогда
        СтрокаИстории = История.Добавить();
        СтрокаИстории.Начало = Фон.Начало;
        СтрокаИстории.Запуск = Фон;
    КонецЕсли;
КонецЦикла;
История.Сортировать("Начало Убыв");
"#);
                    "История.ВыгрузитьКолонку(\"Запуск\")"
                },
                "get_background_job"=>{code.push_str("Список = Новый Массив; Список.Добавить(Задание);\n");"Список"},
                _=>"ФоновыеЗадания.ПолучитьФоновыеЗадания()"
            };
            let fields=if name=="list_scheduled_jobs"{r#"Новый Структура("id,name,enabled", Строка(Элемент.УникальныйИдентификатор), Элемент.Наименование, Элемент.Использование)"#}else{r#"Новый Структура("id,method,state,start", Строка(Элемент.УникальныйИдентификатор), Элемент.ИмяМетода, Строка(Элемент.Состояние), XMLСтрока(Элемент.Начало))"#};
            code.push_str(&format!(r#"Ряды = Новый Массив;
Для Каждого Элемент Из {source} Цикл
    Если Ряды.Количество() >= {limit} Тогда Прервать; КонецЕсли;
    Ряды.Добавить({fields});
КонецЦикла;
Писатель = Новый ЗаписьJSON;
Писатель.УстановитьСтроку();
ЗаписатьJSON(Писатель, Ряды);
Сообщить(Писатель.Закрыть());"#));
        }
        _=>return Err("Неизвестная команда".into())
    }
    if matches!(
        name,
        "job_run" | "job_cancel" | "job_history" | "get_background_job"
    ) {
        code.push_str("\nКонецЕсли;");
    }
    Ok(json!({"code":code,"mode":mode,"timeout":timeout}))
}
pub fn response(name: &str, v: Value) -> Result<Value> {
    if v["error"] != "" || v.get("result").is_none() {
        return Err("Ошибка исполнения в 1С. Проверьте журнал и состояние перед повтором".into());
    }
    if name != "execute_bsl" {
        let result = v["result"].as_str().unwrap_or_default();
        match result {
            "job_missing" => return Err("Задание не найдено или недоступно".into()),
            "job_disabled" => return Err("Регламентное задание отключено".into()),
            _ => {}
        }
        if let Some(state) = result.strip_prefix("job_inactive:") {
            return Err(format!(
                "Отмена невозможна. Текущее состояние задания — {state}"
            ));
        }
    }
    if matches!(name, "execute_bsl" | "job_run" | "job_cancel") {
        return Ok(v);
    }
    let rows: Value = serde_json::from_str(v["result"].as_str().unwrap_or_default())
        .map_err(|_| "Нет списка заданий")?;
    if !rows.is_array() {
        return Err("Ожидался список заданий".into());
    }
    Ok(json!({"rows":rows}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_errors_leave_user_bsl_output_intact() {
        for (tool, marker, message) in [
            ("job_history", "job_missing", "не найдено"),
            ("get_background_job", "job_missing", "не найдено"),
            ("job_run", "job_disabled", "отключено"),
            (
                "job_cancel",
                "job_inactive:Задание выполнено",
                "Задание выполнено",
            ),
        ] {
            let body = json!({"error":"","result":marker});
            assert!(response(tool, body.clone()).unwrap_err().contains(message));
            assert_eq!(response("execute_bsl", body.clone()).unwrap(), body);
        }
    }

    #[test]
    fn history_limits_merged_runs() {
        let args = json!({"job_id":uuid::Uuid::new_v4().to_string(),"limit":1});
        let body = prepare("job_history", &args).unwrap();
        let code = body["code"].as_str().unwrap();
        assert!(code.contains("Структура(\"РегламентноеЗадание\", Задание)"));
        assert!(code.contains("Структура(\"Ключ\", КлючЗадания)"));
        assert!(code.contains("Фон.РегламентноеЗадание = Неопределено И Фон.ИмяМетода"));
        assert!(code.find("Сортировать").unwrap() < code.find("Количество() >= 1").unwrap());
    }
}
