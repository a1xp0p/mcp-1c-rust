use super::*;
use reqwest::{Client, Url};
use std::time::Duration;

pub struct Connection {
    url: Url,
    full: bool,
    execute: bool,
    bridge: Option<epf::Bridge>,
    client: Client,
    max_mib: usize,
    user: String,
    pub(super) password: String,
}
impl Connection {
    // Секреты не попадают в URL, перенаправления, журнал или текст ошибки.
    pub fn endpoint(base: &str) -> Result<Url> {
        let u = Url::parse(base).map_err(|_| "Проверьте адрес сервиса")?;
        // Протокол выбирает пользователь. Автоматического перехода с HTTPS на HTTP нет.
        if !matches!(u.scheme(), "https" | "http")
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
        {
            return Err(
                "Укажите адрес HTTP или HTTPS без логина, пароля, параметров и фрагмента".into(),
            );
        }
        Ok(u)
    }
    pub fn new(base: &str, user: String, password: String) -> Result<Self> {
        Self::with_limits(base, user, password, 30, 16)
    }
    /// Предел задаётся для всего ответа, в том числе переданного частями без Content-Length.
    pub fn with_limits(
        base: &str,
        user: String,
        password: String,
        timeout: u64,
        max_mib: usize,
    ) -> Result<Self> {
        if !(1..=3600).contains(&timeout) || !(1..=512).contains(&max_mib) {
            return Err("Укажите таймаут 1–3600 с и размер 1–512 МиБ".into());
        }
        let url = Self::endpoint(base)?;
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(timeout))
            .build()
            .map_err(|_| "Ошибка HTTP-клиента")?;
        Ok(Self {
            url,
            full: false,
            execute: false,
            bridge: None,
            max_mib,
            client,
            user,
            password,
        })
    }
    /// Только локальные настройки подключения могут разрешить запись.
    pub fn with_access(mut self, mode: &str) -> Result<Self> {
        if mode == "execute"
            && self.url.scheme() != "https"
            && !matches!(
                self.url.host_str(),
                Some("localhost" | "127.0.0.1" | "[::1]")
            )
        {
            return Err("Для execute нужен HTTPS или loopback".into());
        }
        self.execute = mode == "execute" && self.bridge.is_none();
        self.full = match mode {
            "read_only" => false,
            "full" if self.bridge.is_none() => true,
            "execute" if self.execute => false,
            _ => return Err("Укажите read_only, full или execute для HTTP".into()),
        };
        Ok(self)
    }
    pub fn full_access(&self) -> bool {
        self.full && self.bridge.is_none()
    }
    pub fn execution_access(&self) -> bool {
        self.execute && self.bridge.is_none()
    }
    pub fn is_http(&self) -> bool {
        self.bridge.is_none()
    }
    pub fn local(bridge: epf::Bridge) -> Result<Self> {
        let mut c = Self::new("http://127.0.0.1", String::new(), String::new())?;
        c.bridge = Some(bridge);
        Ok(c)
    }
    pub(crate) async fn call(
        &self,
        name: &str,
        a: &mut Value,
        trace: &mut diagnostics::Trace<'_>,
    ) -> Result<Value> {
        trace.source(if self.bridge.is_some() { "EPF" } else { "HTTP" });
        let write = records::is_mutation(name);
        let execution = jobs::execution(name);
        if write && !self.full_access() {
            return Err("Подключение только для чтения".into());
        }
        if name == "compare_records" {
            records::validate(name, a)?;
            let mut first = a.clone();
            first.as_object_mut().unwrap().remove("other_uuid");
            let mut second = first.clone();
            second["uuid"] = a["other_uuid"].clone();
            let left = Box::pin(self.call("read_record", &mut first, trace)).await?;
            let right = Box::pin(self.call("read_record", &mut second, trace)).await?;
            return records::compare(a, &left, &right);
        }
        let (route, post) = match name {
            "job_diagnose" => {
                jobs::diagnose(a)?;
                ("job-diagnose", true)
            }
            _ if execution => {
                if !self.execution_access() {
                    return Err("Нет разрешения execute".into());
                }
                let payload = jobs::prepare(name, a)?;
                let info = Box::pin(self.call("service_version", &mut json!({}), trace)).await?;
                if info["execute_protocol"] != "mcp-1c-rust/execute-1"
                    || info["can_execute"] != true
                {
                    return Err(
                        "Нужен защищённый HTTP-сервис execute-1 и разрешение пользователя".into(),
                    );
                }
                *a = payload;
                ("execute", true)
            }
            "service_info" => ("version", false),
            "extension_inventory" => ("extensions-info", false),
            "read_record" | "create_record" | "update_record" | "delete_record" => {
                records::validate(name, a)?;
                let info = Box::pin(self.call("service_version", &mut json!({}), trace)).await?;
                if info["record_protocol"] != "mcp-1c-rust/records-1" {
                    if write {
                        return Err(
                            "Нужен собственный CFE с поддержкой записи. Изменения не отправлены"
                                .into(),
                        );
                    }
                    let result =
                        Box::pin(self.call("query_package", &mut records::read_package(a), trace))
                            .await?;
                    return records::from_package(a, &result);
                }
                if write && info["can_write"] != true {
                    return Err("У пользователя 1С нет роли MCP_Запись".into());
                }
                a["operation"] = json!(name);
                if write {
                    ("record-write", true)
                } else {
                    ("record-read", true)
                }
            }
            "service_version" => ("version", false),
            "live_extensions" => ("extensions", false),
            "get_configuration_info" => ("configuration", false),
            "get_metadata_tree" => ("metadata", false),
            "get_object_structure" => ("object", false),
            "get_storage_structure" => ("storage", false),
            "get_form_structure" if a["form_name"].is_null() => ("form", false),
            "analyze_subsystems" => ("subsystems", false),
            "count_records" => ("count", true),
            "validate_query" => ("validate-query", true),
            "query_package" => {
                if self.bridge.is_some() {
                    return Err("Пакетам нужен HTTP-сервис с query-package".into());
                }
                queries::prepare(a)?;
                if a.get("run_id").is_some() {
                    // Проверяем версию отдельным GET до единственной отправки POST.
                    let version =
                        Box::pin(self.call("service_version", &mut json!({}), trace)).await?;
                    if version["package_protocol"] == "mcp-1c-rust/1" {
                        queries::prepare_distribution(a)?;
                    } else {
                        let release = version["version"]
                            .as_str()
                            .unwrap_or("")
                            .split('.')
                            .take(2)
                            .map(str::parse::<u32>)
                            .collect::<std::result::Result<Vec<_>, _>>()
                            .map_err(|_| "Неизвестная версия HTTP-сервиса")?;
                        if release.as_slice() < [0, 11].as_slice() {
                            return Err("Нет подтверждения query_package/1. Требуется совместимый сервис 0.11+ или явный protocol=legacy для локального обработчика".into());
                        }
                    }
                }
                ("query-package", true)
            }
            "execute_query" => {
                // Ограничиваем пакет одним чтением. Окончательную проверку прав выполняет сама 1С.
                let mut q = a["query"].as_str().unwrap().trim();
                while q.starts_with("//") {
                    q = q
                        .split_once('\n')
                        .map(|(_, tail)| tail.trim_start())
                        .unwrap_or_default()
                }
                if a["parameters"].as_object().is_some_and(|params| {
                    params
                        .keys()
                        .any(|k| k.is_empty() || k.contains('&') || k.contains(char::is_whitespace))
                }) {
                    return Err("Проверьте имена параметров запроса".into());
                }
                if q.contains(';')
                    || !matches!(
                        q.split_whitespace()
                            .next()
                            .unwrap_or_default()
                            .to_uppercase()
                            .as_str(),
                        "ВЫБРАТЬ" | "SELECT"
                    )
                {
                    return Err("Допускается один запрос ВЫБРАТЬ".into());
                }
                a["query"] = json!(q);
                if a["limit"].is_null() {
                    a["limit"] = json!(100)
                }
                ("query", true)
            }
            "get_event_log" => {
                // Неизвестный или пустой фильтр может незаметно расширить объём выдачи.
                if a["level"].as_str().is_some_and(|s| {
                    !matches!(s, "Ошибка" | "Предупреждение" | "Информация" | "Примечание")
                }) || ["user", "start_date", "end_date"]
                    .iter()
                    .any(|k| a[*k].as_str().is_some_and(|s| s.trim().is_empty()))
                    || a["event"].as_array().is_some_and(|v| {
                        v.iter()
                            .any(|s| s.as_str().unwrap_or_default().trim().is_empty())
                    })
                {
                    return Err("Проверьте фильтры журнала регистрации".into());
                }
                a["limit"] = json!(a["limit"].as_u64().unwrap_or(50).min(500));
                ("eventlog", true)
            }
            _ => return Err("Этот вызов требует XML-выгрузку".into()),
        };
        let dates = if route == "query" {
            query::prepare(a)?
        } else {
            0
        };
        let mut u = self.url.clone();
        {
            let mut p = u.path_segments_mut().map_err(|_| "Неверный URL")?;
            p.pop_if_empty().push(route);
            if matches!(route, "object" | "storage" | "form") {
                for k in ["object_type", "object_name"] {
                    let s = a[k].as_str().unwrap();
                    if !s.split('.').all(|part| {
                        !part.is_empty() && part.chars().all(|c| c == '_' || c.is_alphanumeric())
                    }) {
                        return Err("Неверное имя объекта".into());
                    }
                    p.push(s);
                }
            }
        }
        // Сохраняем только маршрут сервиса, без адреса подключения и заголовков.
        trace.route(
            post,
            u.path()
                .strip_prefix(self.url.path().trim_end_matches('/'))
                .unwrap_or(route),
        );
        if post {
            trace.payload("http_request", a)
        }
        if let Some(b) = &self.bridge {
            return query::checked(b.exchange(route, u.path(), post, a).await?, dates);
        }
        let mut r = if post {
            self.client
                .post(u)
                .json(a)
                .header("Content-Type", "application/json; charset=utf-8")
        } else {
            self.client.get(u)
        };
        if execution {
            r = r
                .header("X-MCP-Access", "execute")
                .timeout(Duration::from_secs(a["timeout"].as_u64().unwrap()));
        }
        if name == "query_package" {
            r = r.timeout(Duration::from_secs(a["timeout"].as_u64().unwrap()))
        }
        if write {
            r = r.header("X-MCP-Access", "full");
        }
        if !self.user.is_empty() {
            r = r.basic_auth(&self.user, Some(&self.password))
        }
        let mut resp = r.send().await.map_err(|e| {
            if write || execution {
                "Соединение прервано. Статус записи неизвестен, проверьте данные перед повтором"
            } else if e.is_timeout() {
                "Истёк таймаут HTTP-запроса к 1С"
            } else {
                "Сервис 1С недоступен. Проверьте адрес и сертификат"
            }
        })?;
        trace.status(resp.status().as_u16());
        if name == "query_package" && matches!(resp.status().as_u16(), 404 | 405 | 501) {
            return Err("Сервис не поддерживает query-package. Обновите расширение".into());
        }
        if write && !resp.status().is_success() {
            return Err(match resp.status().as_u16() {
                403 => "Запись запрещена ролью или правами 1С",
                409 => "Конфликт версии, состояние объекта или ссылки не допускают изменение",
                400 => "1С отклонила данные. Проверьте поля и ограничения",
                _ => "Статус записи неизвестен. Проверьте данные перед повтором",
            }
            .into());
        }
        if !resp.status().is_success() {
            return Err(format!("1С вернула HTTP {}", resp.status().as_u16()));
        }
        let limit = if name == "query_package" {
            1024 * 1024
        } else {
            self.max_mib * 1024 * 1024
        };
        let too_large = || format!("Ответ 1С больше {} МиБ", self.max_mib);
        if resp.content_length().is_some_and(|n| n > limit as u64) {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        while let Some(b) = resp.chunk().await.map_err(|e| {
            if e.is_timeout() {
                "Истёк таймаут HTTP-запроса к 1С"
            } else {
                "Ошибка чтения ответа"
            }
        })? {
            if bytes.len() + b.len() > limit {
                return Err(too_large());
            }
            bytes.extend_from_slice(&b)
        }
        trace.size(bytes.len());
        let v: Value =
            serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
                .map_err(|_| "Ожидался JSON от 1С")?;
        if execution {
            return jobs::response(name, v);
        }
        if name == "job_diagnose"
            && (v["contract_version"] != "JOB-DIAG-1" || v["request_id"] != a["request_id"])
        {
            return Err("Сервис не подтвердил JOB-DIAG-1".into());
        }
        if name == "service_info" {
            if !v["version"].is_string() {
                return Err("Нет версии HTTP-сервиса".into());
            }
            return Ok(
                json!({"version":v["version"],"access":if self.execution_access(){"execute"}else if self.full_access(){"full"}else{"read_only"},"can_execute":self.execution_access()&&v["execute_protocol"]=="mcp-1c-rust/execute-1"&&v["can_execute"]==true,"record_protocol":v["record_protocol"],"role_write":v["can_write"]==true,"can_write":self.full_access()&&v["record_protocol"]=="mcp-1c-rust/records-1"&&v["can_write"]==true,"package_protocol":v["package_protocol"]}),
            );
        }
        if name == "extension_inventory" {
            let entries = v.as_array().ok_or("Нет сведений о расширениях")?;
            let items=entries.iter().map(|x|json!({"name":x["name"],"version":x["version"],"active":x["active"],"safe_mode":x["safe_mode"],"scope":x["scope"],"uuid":x["uuid"],"install_hash":x["install_hash"]})).collect::<Vec<_>>();
            return Ok(json!({"source":"live","items":items}));
        }
        if write
            && (v["operation"] != a["operation"]
                || v["committed"] != true
                // Подтверждаем только пометку, даже если сервис старой версии.
                || v["deleted"] == true
                || (name == "delete_record" && v["marked"] != true)
                || !v["uuid"]
                    .as_str()
                    .is_some_and(|s| uuid::Uuid::parse_str(s).is_ok())
                || (name != "create_record" && v["uuid"] != a["uuid"]))
        {
            return Err("Запись не подтверждена. Проверьте состояние в 1С перед повтором".into());
        }
        if name == "live_extensions" {
            return live::inspect(&v, a);
        }
        trace.payload("http_response", &v);
        if name == "query_package" && a.get("run_id").is_some() {
            return queries::response(v, a);
        }
        if !v.is_object() || !v["error"].is_null() {
            return Err("Сервис 1С отклонил запрос или вернул неверный формат".into());
        }
        if name == "query_package" {
            return queries::response(v, a);
        }
        query::checked(v, dates)
    }
}
