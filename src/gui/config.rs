//! Настройки редактора храним отдельно от данных PIM. В конфигурации допустима
//! только ссылка на пароль, его значение не возвращаем даже в предпросмотр.
use super::*;
use crate::{Connection, Dump, Server};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Settings {
    pub bases: Vec<Base>,
    active: usize,
    mode: String,
    format: String,
    name: String,
    debug: bool,
    bodies: bool,
    console: String,
    clean: bool,
    log: String,
    project: String,
    port: u16,
    epf_dump: String,
    index_dir: String,
    memory_dir: String,
    memory_id: String,
    memory_write: bool,
    epf_sarif: String,
    epf_junit: String,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Base {
    name: String,
    base: String,
    user: String,
    dump: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    memory_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    sarif: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    junit: String,
    password_env: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    credential: String,
    timeout: u64,
    max_mib: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    access: String,
}
impl Default for Base {
    fn default() -> Self {
        Self {
            name: String::new(),
            base: String::new(),
            user: String::new(),
            dump: String::new(),
            memory_id: String::new(),
            sarif: String::new(),
            junit: String::new(),
            password_env: String::new(),
            credential: String::new(),
            timeout: 30,
            max_mib: 16,
            access: String::new(),
        }
    }
}
fn vault(url: &str, user: &str, id: &str) -> Result<keyring::Entry> {
    Connection::endpoint(url)?;
    if user.is_empty() || uuid::Uuid::parse_str(id).is_err() {
        return Err("Проверьте адрес, пользователя и идентификатор пароля".into());
    }
    // Даже подмена адреса или смена протокола в файле не раскрывает сохранённый пароль.
    let key = Sha256::digest(json!([url, user, id]).to_string());
    // Сохраняем идентификатор службы для ранее записанных паролей Windows.
    keyring::Entry::new(
        "mcp-1c-rust",
        &key.iter().map(|b| format!("{b:02x}")).collect::<String>(),
    )
    .map_err(|_| "Хранилище Windows недоступно".into())
}
pub(crate) fn read_password(url: &str, user: &str, id: &str) -> Result<String> {
    vault(url, user, id)?
        .get_password()
        .map_err(|_| "Пароль не найден. Запишите его для этого адреса и логина в Windows".into())
}
pub(super) fn secret(b: &Base, password: &str, remove: bool) -> Result<Value> {
    if remove {
        let entry = vault(&b.base, &b.user, &b.credential)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => return Ok(json!("")),
            _ => return Err("Ошибка удаления пароля".into()),
        }
    }
    if password.is_empty() {
        return Err("Введите пароль".into());
    }
    let id = if b.credential.is_empty() {
        uuid::Uuid::new_v4().to_string()
    } else {
        b.credential.clone()
    };
    vault(&b.base, &b.user, &id)?
        .set_password(password)
        .map_err(|_| "Не удалось сохранить пароль в Windows")?;
    Ok(json!(id))
}
// Стандартная проверка --bases остаётся в библиотеке. Секреты Windows доступны
// только консольному клиенту, без изменения API встраиваемого сервера.
pub(crate) fn open_bases(
    mut rows: Value,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<Server> {
    let mut protected = vec![];
    for row in rows.as_array_mut().ok_or("Ожидается список баз")? {
        if let Some(id) = row.as_object_mut().and_then(|o| o.remove("credential")) {
            let mut b: Base = decode(row.clone())?;
            b.credential = id.as_str().ok_or("Неверная ссылка на пароль")?.to_owned();
            if !b.credential.is_empty() {
                if !b.password_env.is_empty() {
                    return Err("Выберите один источник пароля".into());
                }
                protected.push(b)
            }
        }
    }
    let mut server = Server::from_bases(&rows, lookup)?;
    for b in protected {
        let pass = read_password(&b.base, &b.user, &b.credential)?;
        let target = server
            .bases
            .get_mut(b.name.trim())
            .ok_or("База не найдена")?;
        target.online = Some(
            Connection::with_limits(&b.base, b.user, pass, b.timeout, b.max_mib)?.with_access(
                if b.access.is_empty() {
                    "read_only"
                } else {
                    &b.access
                },
            )?,
        );
    }
    Ok(server)
}
fn absolute(path: &str) -> Result<()> {
    if !path.is_empty() && (!Path::new(path).is_absolute() || path.contains(['\0', '\r', '\n'])) {
        return Err("Укажите полный путь на диске".into());
    }
    Ok(())
}
impl Base {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.access.as_str(), "" | "read_only" | "full")
            || (!self.access.is_empty() && self.base.is_empty())
        {
            return Err("Проверьте режим доступа к базе".into());
        }
        if self.name.trim().is_empty() {
            return Err("Введите название подключения".into());
        }
        if self.base.is_empty() && self.dump.is_empty() {
            return Err("Укажите HTTP-сервис или XML-выгрузку".into());
        }
        absolute(&self.dump)?;
        if !self.base.is_empty() {
            Connection::endpoint(&self.base)?;
            if !(1..=3600).contains(&self.timeout) || !(1..=512).contains(&self.max_mib) {
                return Err("Таймаут 1–3600 с, ответ 1–512 МиБ".into());
            }
            if !self.credential.is_empty()
                && (uuid::Uuid::parse_str(&self.credential).is_err()
                    || !self.password_env.is_empty())
            {
                return Err("Проверьте источник пароля".into());
            }
            if !self.password_env.is_empty()
                && (!self.password_env.starts_with("MCP_1C_PASSWORD_")
                    || !self
                        .password_env
                        .chars()
                        .all(|c| c == '_' || c.is_ascii_alphanumeric()))
            {
                return Err("Укажите имя переменной MCP_1C_PASSWORD_…".into());
            }
            if self.user.is_empty()
                && (!self.credential.is_empty() || !self.password_env.is_empty())
            {
                return Err("Укажите пользователя 1С".into());
            }
        }
        Ok(())
    }
    pub fn check(&self, password: String) -> Result<Value> {
        self.validate()?;
        let mut parts = vec![];
        if !self.dump.is_empty() {
            Dump::open(Path::new(&self.dump))?;
            parts.push("XML открыт".to_string());
        }
        if !self.base.is_empty() {
            let pass = if !password.is_empty() {
                password
            } else if !self.credential.is_empty() {
                read_password(&self.base, &self.user, &self.credential)?
            } else if !self.password_env.is_empty() {
                std::env::var(&self.password_env).map_err(|_| "Переменная пароля не задана")?
            } else {
                String::new()
            };
            let server = Server {
                online: Some(Connection::with_limits(
                    &self.base,
                    self.user.clone(),
                    pass,
                    self.timeout,
                    self.max_mib,
                )?),
                ..Default::default()
            };
            let info = tokio::runtime::Runtime::new()
                .map_err(|_| "Ошибка запуска HTTP")?
                .block_on(server.call("get_configuration_info", json!({})))?;
            parts.push(format!(
                "Сервис доступен · {}",
                info["name"]
                    .as_str()
                    .ok_or("Сервис не вернул имя конфигурации")?
            ));
        }
        Ok(json!(parts.join(" · ")))
    }
}
fn pair(args: &mut Vec<String>, flag: &str, value: &str) {
    if !value.is_empty() {
        args.extend([flag.to_string(), value.to_string()])
    }
}
pub(super) struct Plan {
    pub preview: Value,
    pub section: String,
    pub name: String,
    pub snapshot: Option<(PathBuf, Vec<u8>)>,
}
fn attach_reports(args: &mut Vec<String>, sarif: &str, junit: &str) -> Result<()> {
    for (flag, path) in [("--sarif", sarif), ("--junit", junit)] {
        absolute(path)?;
        if !path.is_empty() && !Path::new(path).is_file() {
            return Err(format!("{flag} · Выберите существующий файл отчёта"));
        }
        pair(args, flag, path);
    }
    Ok(())
}
impl Base {
    fn notes_key(&self) -> &str {
        if self.memory_id.trim().is_empty() {
            self.name.trim()
        } else {
            self.memory_id.trim()
        }
    }
}
impl Settings {
    // Пути к отчётам относятся к одиночному запуску, CLI не принимает их в --bases.
    pub fn export_bases(&self) -> Result<Vec<Base>> {
        let mut keys = BTreeSet::new();
        let mut rows = self.bases.clone();
        for row in &mut rows {
            if !keys.insert(row.notes_key().to_string()) {
                return Err("Укажите уникальные ключи памяти для баз".into());
            }
            row.sarif.clear();
            row.junit.clear();
        }
        Ok(rows)
    }
    pub fn plan(&self, dir: &Path, exe: &Path) -> Result<Plan> {
        let mut args = vec!["--stdio".to_string()];
        if std::env::args_os().nth(1).is_some_and(|a| a == "--mcp-1c") {
            args.insert(0, "--mcp-1c".to_owned());
        }
        let mut snapshot = None;
        let mut names = BTreeSet::new();
        if self.name.is_empty()
            || !self
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            || matches!(
                self.name.as_str(),
                "__proto__" | "constructor" | "prototype"
            )
        {
            return Err("Имя сервера — латиница, цифры, дефис и подчёркивание".into());
        }
        if self.clean {
            args.push("--no-mcp-env".into())
        }
        for b in &self.bases {
            b.validate().map_err(|e| format!("{} · {e}", b.name))?;
            if !names.insert(b.name.trim().to_lowercase()) {
                return Err("Названия баз должны быть уникальными".into());
            }
        }
        let has_env = |b: &Base| !b.password_env.is_empty() && !b.base.is_empty();
        match self.mode.as_str() {
            "multi" => {
                if self.bases.is_empty() {
                    return Err("Добавьте хотя бы одну базу".into());
                }
                if !self.project.is_empty() {
                    return Err("Для записи в проект выберите одну базу или справку".into());
                }
                if self.clean && self.bases.iter().any(has_env) {
                    return Err("Для переменной пароля разрешите чтение окружения".into());
                }
                // Снимок неизменяемый. Экспорт для другого клиента не расширит доступ первого.
                let bytes = serde_json::to_vec_pretty(&self.export_bases()?)
                    .map_err(|_| "Ошибка формирования списка баз")?;
                let path = dir.join(format!(
                    "bases-{}.json",
                    Sha256::digest(&bytes)
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>()
                ));
                pair(&mut args, "--bases", &path.to_string_lossy());
                snapshot = Some((path, bytes));
            }
            "single" => {
                let b = self.bases.get(self.active).ok_or("Выберите базу")?;
                if !b.base.is_empty() {
                    if self.clean && has_env(b) {
                        return Err("Для переменной пароля разрешите чтение окружения".into());
                    }
                    pair(&mut args, "--base", &b.base);
                    if b.access == "full" {
                        pair(&mut args, "--access", "full");
                    }
                    pair(&mut args, "--user", &b.user);
                    pair(&mut args, "--credential", &b.credential);
                    pair(&mut args, "--password-env", &b.password_env);
                    pair(&mut args, "--request-timeout", &b.timeout.to_string());
                    pair(&mut args, "--max-response-size", &b.max_mib.to_string());
                }
                pair(&mut args, "--dump", &b.dump);
                if !b.dump.is_empty() {
                    attach_reports(&mut args, &b.sarif, &b.junit)?
                }
            }
            "reference" => {}
            "epf" => {
                absolute(&self.epf_dump)?;
                pair(&mut args, "--epf-port", &self.port.to_string());
                pair(&mut args, "--dump", &self.epf_dump);
                if !self.epf_dump.is_empty() {
                    attach_reports(&mut args, &self.epf_sarif, &self.epf_junit)?
                }
            }
            _ => return Err("Выберите режим работы".into()),
        }
        let dumps: Vec<&str> = match self.mode.as_str() {
            "multi" => self.bases.iter().map(|b| b.dump.as_str()).collect(),
            "single" => vec![&self.bases[self.active].dump],
            "epf" => vec![&self.epf_dump],
            _ => vec![],
        };
        if !self.index_dir.is_empty() && dumps.iter().any(|d| !d.is_empty()) {
            absolute(&self.index_dir)?;
            let dir = Path::new(&self.index_dir);
            if dir.is_file() {
                return Err("Для индекса выберите каталог".into());
            }
            let normalized = |p: &Path| {
                p.canonicalize()
                    .unwrap_or_else(|_| p.to_owned())
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .replace('/', "\\")
                    .to_lowercase()
            };
            for dump in dumps.into_iter().filter(|d| !d.is_empty()) {
                if Path::new(&normalized(dir)).starts_with(normalized(Path::new(dump))) {
                    return Err("Выберите каталог индекса вне выгрузок".into());
                }
            }
            pair(&mut args, "--index-dir", &self.index_dir);
        }
        if !self.memory_dir.is_empty() {
            absolute(&self.memory_dir)?;
            let dir = Path::new(&self.memory_dir);
            if dir.parent().is_none() || dir.is_file() || (!self.memory_write && !dir.is_dir()) {
                return Err("Для чтения памяти выберите существующий отдельный каталог".into());
            }
            pair(&mut args, "--memory-dir", &self.memory_dir);
            if self.mode != "multi" {
                let key = if self.mode == "single" {
                    self.bases[self.active].notes_key()
                } else {
                    self.memory_id.trim()
                };
                if key.is_empty() {
                    return Err("Укажите ключ локальной памяти".into());
                }
                pair(&mut args, "--memory-id", key);
            }
            if self.memory_write {
                args.push("--memory-write".into())
            }
        }
        absolute(&self.project)?;
        if !cfg!(feature = "project") && !self.project.is_empty() {
            return Err("Нужна сборка с feature project".into());
        }
        pair(&mut args, "--project-root", &self.project);
        if self.debug {
            args.push("--debug".into());
            if self.bodies {
                args.push("--debug-json".into())
            }
            absolute(&self.log)?;
            pair(&mut args, "--log-file", &self.log)
        }
        match self.console.as_str() {
            "quiet" => args.push("--quiet".into()),
            "verbose" => args.push("--verbose".into()),
            "normal" => {}
            _ => return Err("Неизвестный режим stderr".into()),
        }
        let (section, entry) = match self.format.as_str() {
            "standard" => ("mcpServers", json!({"command":exe,"args":args})),
            "vscode" => ("servers", json!({"type":"stdio","command":exe,"args":args})),
            "opencode" => {
                args.insert(0, exe.to_string_lossy().to_string());
                ("mcp", json!({"type":"local","command":args,"enabled":true}))
            }
            _ => return Err("Неизвестный формат".into()),
        };
        Ok(Plan {
            preview: json!({(section):{(self.name.as_str()):entry}}),
            section: section.into(),
            name: self.name.clone(),
            snapshot,
        })
    }
}
impl Plan {
    // Обновляется только выбранный сервер. Невалидный JSON и JSONC не перезаписываем.
    pub fn merge(&self, mut target: Value) -> Result<Value> {
        let section = target
            .as_object_mut()
            .ok_or("В файле ожидается объект JSON")?
            .entry(&self.section)
            .or_insert_with(|| json!({}));
        let map = section
            .as_object_mut()
            .ok_or("В файле уже есть несовместимый раздел")?;
        map.insert(
            self.name.clone(),
            self.preview[&self.section][&self.name].clone(),
        );
        Ok(target)
    }
}
