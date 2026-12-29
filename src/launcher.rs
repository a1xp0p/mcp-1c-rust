//! Реестр запуска 1С и установка MCP_HTTPService. Доступны только из локального
//! интерфейса. В каталог инструментов для модели эти операции не добавляются.
use crate::{Connection, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows::{Win32::UI::WindowsAndMessaging::*, core::HSTRING};

fn decode(bytes: &[u8]) -> String {
    if let Some(b) = bytes.strip_prefix(&[255, 254]) {
        return encoding_rs::UTF_16LE.decode(b).0.into_owned();
    }
    if let Some(b) = bytes.strip_prefix(&[254, 255]) {
        return encoding_rs::UTF_16BE.decode(b).0.into_owned();
    }
    let b = bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes);
    std::str::from_utf8(b)
        .map(str::to_owned)
        .unwrap_or_else(|_| encoding_rs::WINDOWS_1251.decode(b).0.into_owned())
}
fn read(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    Some(decode(&fs::read(path).ok()?))
}
fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
// Отбираем только адресные свойства. Никогда не передаём в окно исходный Connect,
// пароль, дополнительные параметры запуска или сохранённые реквизиты 1С.
fn parse(text: &str) -> Vec<Value> {
    let mut rows = vec![];
    let mut name = "";
    let re = regex::Regex::new(r#"(?i)(?:^|;)\s*(file|srvr|ref|ws)\s*=\s*(?:"([^"]*)"|([^;]*))"#)
        .unwrap();
    for line in text.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            name = s.trim();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if name.is_empty() || !key.trim().eq_ignore_ascii_case("connect") {
            continue;
        }
        let mut props = std::collections::BTreeMap::new();
        for c in re.captures_iter(value) {
            props.insert(
                c[1].to_ascii_lowercase(),
                c.get(2).or(c.get(3)).unwrap().as_str().trim(),
            );
        }
        let (kind, target, url) = if let Some(file) = props.get("file").filter(|p| !p.is_empty()) {
            ("file", file.to_string(), String::new())
        } else if let (Some(s), Some(r)) = (props.get("srvr"), props.get("ref")) {
            if s.is_empty() || r.is_empty() {
                continue;
            }
            ("server", format!("{s}\\{r}"), String::new())
        } else if let Some(ws) = props.get("ws") {
            let Ok(u) = Connection::endpoint(ws) else {
                continue;
            };
            let address = u.as_str().trim_end_matches('/').to_owned();
            let url = if address.to_ascii_lowercase().ends_with("/hs/mcp-1c") {
                address.clone()
            } else {
                format!("{address}/hs/mcp-1c")
            };
            ("web", address, url)
        } else {
            continue;
        };
        let id = hash(json!([name, kind, target]).to_string().as_bytes());
        rows.push(json!({"id":id,"name":name,"kind":kind,"target":target,"url":url}))
    }
    rows
}
fn registry(roots: &[PathBuf]) -> Vec<Value> {
    let mut paths = vec![];
    for dir in roots {
        paths.push(dir.join("ibases.v8i"));
        if let Some(cfg) = read(&dir.join("1cestart.cfg")) {
            for line in cfg.lines() {
                if let Some((k, v)) = line.split_once('=')
                    && k.trim().eq_ignore_ascii_case("CommonInfoBases")
                {
                    let path = dir.join(v.trim().trim_matches('"'));
                    if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("v8i"))
                    {
                        paths.push(path)
                    }
                }
            }
        }
    }
    let mut items = vec![];
    let mut seen = BTreeSet::new();
    for path in paths {
        if let Some(text) = read(&path) {
            for row in parse(&text) {
                if seen.insert(row["id"].as_str().unwrap().to_string()) {
                    items.push(row)
                }
            }
        }
    }
    items
}
fn entries() -> Vec<Value> {
    let roots = ["APPDATA", "ProgramData"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join("1C").join("1CEStart"))
        .collect::<Vec<_>>();
    registry(&roots)
}
fn platforms() -> Vec<PathBuf> {
    let mut found = vec![];
    for root in ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
    {
        if let Ok(versions) = fs::read_dir(PathBuf::from(root).join("1cv8")) {
            for e in versions.flatten() {
                let exe = e.path().join("bin").join("1cv8.exe");
                if exe.is_file() {
                    found.push(exe)
                }
            }
        }
    }
    found.sort_by_cached_key(|p| {
        std::cmp::Reverse(
            p.parent()
                .and_then(Path::parent)
                .and_then(Path::file_name)
                .unwrap_or_default()
                .to_string_lossy()
                .split('.')
                .filter_map(|s| s.parse::<u32>().ok())
                .collect::<Vec<_>>(),
        )
    });
    found
}
pub fn list() -> Value {
    json!({"entries":entries(),"platforms":platforms()})
}

fn validate(rows: &[Value], ids: &[Value]) -> Result<Vec<Value>> {
    let mut selected = vec![];
    let mut seen = BTreeSet::new();
    for id in ids {
        let row = rows
            .iter()
            .find(|r| r["id"] == *id)
            .ok_or("Список баз изменился. Обновите его")?;
        let path = row["target"].as_str().ok_or("Нет адреса")?;
        if path.starts_with(['-', '/'])
            || path.contains(['\n', '\r', '"', ';'])
            || path.chars().any(char::is_control)
        {
            return Err("Необычный адрес базы. Проверьте список 1С".into());
        }
        match row["kind"].as_str(){
 Some("file") if Path::new(path).is_absolute()&&Path::new(path).join("1Cv8.1CD").is_file()=>{},
 Some("server") if path.matches('\\').count()==1&&!path.contains('/')=>{},
 _=>return Err("Нужна файловая база с 1Cv8.1CD или сервер и имя базы. Для веб-публикации установка недоступна".into())
 }
        if seen.insert(path.to_lowercase()) {
            selected.push(row.clone())
        }
    }
    if selected.is_empty() {
        return Err("Не выбраны базы".into());
    }
    Ok(selected)
}

// Каталог уникален для запуска. Файл передаётся только локальной платформе.
struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) {
        for name in ["service.cfe", "result.log"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
const EXT: &str = "MCP_HTTPService";
fn payload() -> Result<Vec<u8>> {
    #[cfg(has_cfe)]
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/service.cfe")).to_vec();
    #[cfg(not(has_cfe))]
    let bytes = fs::read(
        std::env::current_exe()
            .map_err(|_| "Нет пути программы")?
            .with_file_name("mcp-1c-extension.cfe"),
    )
    .map_err(|_| "Поместите mcp-1c-extension.cfe рядом с программой")?;
    if hash(&bytes) != "74c2b074e51e6de7e44afe0f57b9bd1e737c87c1fbcea26c39a92791c77d98eb" {
        return Err("Неверная контрольная сумма CFE".into());
    }
    Ok(bytes)
}
fn apply(exe: &Path, dir: &Path, row: &Value, user: &str, password: &str) -> Result<()> {
    for action in ["/LoadCfg", "/UpdateDBCfg"] {
        let log = dir.join("result.log");
        let _ = fs::remove_file(&log);
        let mut cmd = Command::new(exe);
        cmd.creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .arg("DESIGNER")
            .arg(if row["kind"] == "file" { "/F" } else { "/S" })
            .arg(row["target"].as_str().unwrap());
        if !user.is_empty() {
            cmd.arg("/N").arg(user);
        }
        if !password.is_empty() {
            cmd.arg("/P").arg(password);
        }
        cmd.args(["/DisableStartupMessages", "/DisableStartupDialogs", "/Out"])
            .arg(&log)
            .arg(action);
        if action == "/LoadCfg" {
            cmd.arg(dir.join("service.cfe"));
        }
        let status = cmd
            .args(["-Extension", EXT])
            .status()
            .map_err(|_| "Не удалось запустить Конфигуратор")?;
        // Не показываем сырой журнал платформы — в нём могут быть параметры соединения.
        if !status.success() {
            let hint = if read(&log)
                .unwrap_or_default()
                .to_lowercase()
                .contains("лиценз")
            {
                "Проверьте лицензию 1С."
            } else {
                "Проверьте права, версию платформы и блокировки."
            };
            return Err(format!(
                "{action}, код {status}. {hint} {}",
                if action == "/UpdateDBCfg" {
                    "Расширение загружено, обновление не завершено. Проверьте Конфигуратор."
                } else {
                    ""
                }
            ));
        }
    }
    Ok(())
}
pub fn install(m: &Value) -> Result<Value> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.try_lock().map_err(|_| "Установка уже идёт")?;
    let rows = validate(&entries(), m["ids"].as_array().ok_or("Выберите базы")?)?;
    let exe = platforms()
        .into_iter()
        .find(|p| m["platform"].as_str() == p.to_str())
        .ok_or("Выберите платформу 1С")?;
    let user = m["user"].as_str().unwrap_or("");
    let pass = m["password"].as_str().unwrap_or("");
    if [user, pass]
        .iter()
        .any(|s| s.starts_with(['-', '/']) || s.contains('"') || s.chars().any(char::is_control))
        || (!pass.is_empty() && user.is_empty())
    {
        return Err("Проверьте имя и пароль. Кавычки и начальные / или - не поддерживаются".into());
    }
    let bytes = payload()?;
    let names = rows
        .iter()
        .map(|r| {
            format!(
                "{}  ({})",
                r["name"].as_str().unwrap(),
                r["target"].as_str().unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let msg = format!(
        "Установить MCP_HTTPService и обновить конфигурацию БД?\n\n{names}\n\nСуществующее расширение будет заменено. Убедитесь, что есть резервные копии. Операцию нельзя отменить. Продолжить?"
    );
    if unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(msg),
            &HSTRING::from("Установка расширения 1С"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND,
        )
    } != IDYES
    {
        return Err("Установка отменена".into());
    }
    let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&path).map_err(|_| "Не удалось создать временный каталог")?;
    let work = Work(path);
    fs::write(work.0.join("service.cfe"), bytes).map_err(|_| "Ошибка записи CFE")?;
    let mut results = vec![];
    for row in rows {
        let result = apply(&exe, &work.0, &row, user, pass);
        results.push(format!(
            "{} — {}",
            row["name"].as_str().unwrap(),
            result
                .err()
                .unwrap_or_else(|| "установлено. Проверьте веб-публикацию сервиса".into())
        ));
    }
    Ok(json!(results.join("\n")))
}
/// Выгрузка и сборка для локальной тестовой базы. Запуск внешнего кода доступен только отдельной командой CLI.
pub fn external(args: &[String]) -> Result<()> {
    let mode = args[0].as_str();
    let run = mode == "--external-run";
    let build = mode == "--external-build";
    if args.len() != if run { 4 } else { 5 } {
        return Err("Укажите 1cv8.exe, каталог файловой базы, исходный файл и для сборки или выгрузки новый каталог".into());
    }
    let exe = platforms()
        .into_iter()
        .find(|p| p.to_str() == Some(&args[1]))
        .ok_or("Проверьте платформу через --list-bases")?;
    let base = std::path::absolute(&args[2]).map_err(|_| "Проверьте путь базы")?;
    if !base.join("1Cv8.1CD").is_file() {
        return Err("Нужна файловая база".into());
    }
    let src = std::path::absolute(&args[3]).map_err(|_| "Проверьте путь файла")?;
    if !src.is_file() {
        return Err("Нет исходного файла".into());
    }
    let suffix = src
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if !build && !matches!(suffix.as_str(), "epf" | "erf") {
        return Err("Нужен файл EPF или ERF".into());
    }
    let mut cmd = Command::new(exe);
    cmd.arg(if run { "ENTERPRISE" } else { "DESIGNER" })
        .arg("/F")
        .arg(base);
    if run {
        cmd.arg("/Execute")
            .arg(src)
            .spawn()
            .map_err(|_| "Запуск не удался")?;
        return Ok(());
    }
    cmd.creation_flags(0x08000000)
        .args(["/DisableStartupMessages", "/DisableStartupDialogs"]);
    let out = std::path::absolute(&args[4]).map_err(|_| "Проверьте каталог результата")?;
    let mut target = out.join(src.file_stem().unwrap());
    if build {
        let data = fs::read_to_string(&src).map_err(|_| "Ожидается XML")?;
        let xml = crate::dump::parse(&data)?;
        let tag = xml
            .root_element()
            .children()
            .find(|n| n.is_element())
            .ok_or("Нет описания объекта")?
            .tag_name()
            .name();
        target.set_extension(match tag {
            "ExternalReport" => "erf",
            "ExternalDataProcessor" => "epf",
            _ => return Err("Нужен внешний отчёт или обработка".into()),
        });
        cmd.arg("/LoadExternalDataProcessorOrReportFromFiles")
            .arg(src)
            .arg(&target);
    } else {
        cmd.arg("/DumpExternalDataProcessorOrReportToFiles")
            .arg(&out)
            .arg(src);
    }
    fs::create_dir(&out).map_err(|_| "Нужен новый каталог результата")?;
    // Сырые сообщения могут содержать пути, тексты модулей и данные входа.
    // Оставляем в каталоге результата только причину из закрытого списка и код выхода.
    let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&path).map_err(|_| "Не удалось создать каталог журнала")?;
    let work = Work(path);
    let log = work.0.join("result.log");
    let status = cmd
        .arg("/Out")
        .arg(&log)
        .status()
        .map_err(|_| "Не удалось запустить Конфигуратор")?;
    if !status.success() {
        let detail = read(&log).unwrap_or_default().to_lowercase();
        let reason = [
            ("лиценз", "лицензия"),
            ("license", "лицензия"),
            ("аутентификац", "вход в базу"),
            ("прав доступа", "права доступа"),
            ("занят", "база занята"),
            ("блокиров", "блокировка"),
            ("xml", "ошибка XML"),
            ("формат", "формат файла"),
            ("не найден", "не найден файл или объект"),
        ]
        .into_iter()
        .find(|(key, _)| detail.contains(key))
        .map(|(_, reason)| reason)
        .unwrap_or("причина не распознана");
        let message = format!("Конфигуратор ({status}) — {reason}");
        let _ = fs::write(out.join("diagnostic.txt"), &message);
        return Err(message);
    }
    if build && !target.metadata().is_ok_and(|m| m.len() > 0)
        || !build
            && !fs::read_dir(out)
                .map_err(|_| "Нет выгрузки")?
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "xml"))
    {
        return Err("Результат не найден".into());
    }
    Ok(())
}
/// Только локальный CLI. Берём известную платформу и базу из списка запуска.
/// Уникальный каталог исключает смешивание удалённых расширений с новой выгрузкой.
pub fn dump_extensions(platform: &str, id: &str, out: &Path) -> Result<Value> {
    let exe = platforms()
        .into_iter()
        .find(|p| p.to_str() == Some(platform))
        .ok_or("Платформа не найдена в --list-bases")?;
    let row = validate(&entries(), &[json!(id)])?.remove(0);
    fs::create_dir(out).map_err(|_| "Укажите новый каталог для выгрузки")?;
    let dir = std::path::absolute(out).map_err(|_| "Неверный путь выгрузки")?;
    let status = Command::new(exe)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .arg("DESIGNER")
        .arg(if row["kind"] == "file" { "/F" } else { "/S" })
        .arg(row["target"].as_str().unwrap())
        .args([
            "/DisableStartupMessages",
            "/DisableStartupDialogs",
            "/DumpConfigToFiles",
        ])
        .arg(&dir)
        .args(["-Format", "Hierarchical", "-AllExtensions"])
        .status()
        .map_err(|_| "Не удалось запустить Конфигуратор")?;
    if !status.success() {
        return Err("Выгрузка не завершена. Проверьте права, вход средствами ОС и лицензию. Каталог может быть неполным".into());
    }
    if fs::read_dir(&dir)
        .map_err(|_| "Нет доступа к выгрузке")?
        .next()
        .is_none()
    {
        return Ok(json!([]));
    }
    crate::Dump::open(&dir)?.call("list_extensions", &json!({}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_formats() {
        let rows = parse(
            "[A]\nConnect=Srvr=\"demo\";Ref=\"base\";Pwd=\"secret\";\n[B]\nConnect=File=\"C:\\Data\";\n[C]\nConnect=ws=\"https://example.org/demo/\";",
        );
        assert_eq!(rows.len(), 3);
        assert!(!json!(rows).to_string().contains("secret"));
        assert_eq!(rows[2]["url"], "https://example.org/demo/hs/mcp-1c");
        assert!(validate(&rows, &[rows[2]["id"].clone()]).is_err());
        assert_eq!(validate(&rows, &[rows[0]["id"].clone()]).unwrap().len(), 1);
        assert!(validate(&rows, &[json!("unknown")]).is_err());
    }
    #[cfg(has_cfe)]
    #[test]
    fn embedded_extension() {
        payload().unwrap();
    }
}
