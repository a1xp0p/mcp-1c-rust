//! Автономный stdio-клиент выбирает базу по имени. В PIM выбор делает пользователь
//! перед запросом, а модель получает сервер только выбранного подключения.
use super::*;
use std::collections::BTreeMap;
use std::path::Path;
impl Server {
    pub fn from_bases(config: &Value, env: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let bases = config
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or("Нужен массив подключений")?;
        let mut result = Self::default();
        for item in bases {
            let entry = item.as_object().ok_or("Нужен объект подключения")?;
            if entry.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "name"
                        | "base"
                        | "user"
                        | "password_env"
                        | "dump"
                        | "timeout"
                        | "max_mib"
                        | "access"
                )
            }) {
                return Err("Проверьте ключи подключения. Пароли в файле запрещены".into());
            }
            let string = |key: &str| {
                item.get(key)
                    .map_or(Ok(""), |v| v.as_str().ok_or("Ожидалась строка"))
            };
            let name = string("name")?.trim();
            if name.is_empty() || result.bases.contains_key(name) {
                return Err("Укажите уникальные имена баз".into());
            }
            let mut s = Self::default();
            let base = string("base")?;
            if !base.is_empty() {
                let var = string("password_env")?;
                let pass = if var.is_empty() {
                    String::new()
                } else {
                    if !var.starts_with("MCP_1C_PASSWORD_")
                        || !var.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
                    {
                        return Err("Используйте имя MCP_1C_PASSWORD_…".into());
                    }
                    env(var).ok_or("Нет пароля в окружении")?
                };
                let number = |key: &str, default: u64| {
                    item.get(key)
                        .map_or(Ok(default), |v| v.as_u64().ok_or("Ожидалось целое число"))
                };
                s.online = Some(Connection::with_limits(
                    base,
                    string("user")?.into(),
                    pass,
                    number("timeout", 30)?,
                    number("max_mib", 16)?
                        .try_into()
                        .map_err(|_| "Размер слишком большой")?,
                )?);
            }
            if let Some(mode) = item.get("access") {
                s.online = Some(
                    s.online
                        .take()
                        .ok_or("Режим доступа требует HTTP")?
                        .with_access(mode.as_str().ok_or("Проверьте access")?)?,
                );
            }
            let path = string("dump")?;
            if !path.is_empty() {
                s.dump = Some(Dump::open(Path::new(path))?)
            }
            if s.dump.is_none() && s.online.is_none() {
                return Err("Укажите base или dump".into());
            }
            result.bases.insert(name.into(), s);
        }
        Ok(result)
    }
    pub(crate) fn named_tools(&self) -> Vec<Value> {
        let mut tools = BTreeMap::new();
        for (base, server) in &self.bases {
            let mut catalog = server.tools();
            if server.dump.is_some() && self.bases.values().filter(|s| s.dump.is_some()).count() > 1
            {
                catalog.push(json!({"name":"compare_configurations","description":"Сравнить две выгрузки. query добавляет анализ влияния объекта в каждой версии","inputSchema":{"type":"object","properties":{"other":{"type":"string"},"query":{"type":"string","minLength":1},"extension":{"type":"string"},"offset":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":1000}},"required":["other"],"additionalProperties":false}}))
            }
            for mut t in catalog {
                let name = t["name"].as_str().unwrap().to_owned();
                if name == "compare_configurations" {
                    crate::schema::describe(&name, &mut t["inputSchema"]["properties"]);
                }
                t["inputSchema"]["properties"]["base"] =
                    json!({"type":"string","enum":[],"description":"Подключение 1С"});
                t["inputSchema"]["required"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("base"));
                let extra = t["inputSchema"]["properties"].get("extension").cloned();
                let tool = tools.entry(name).or_insert(t);
                let props = &mut tool["inputSchema"]["properties"];
                if let Some(extension) = extra {
                    props["extension"] = extension
                }
                props["base"]["enum"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(base));
            }
        }
        tools.into_values().collect()
    }
}
