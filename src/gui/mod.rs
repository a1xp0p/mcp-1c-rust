//! Локальное окно настройки. Запускается только явно, не открывает сетевых портов.
mod config;
use crate::{
    Result,
    diagnostics::{Filter, Journal},
};
use config::{Base, Settings};
pub(crate) use config::{open_bases, read_password};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::{run_return::EventLoopExtRunReturn, windows::WindowExtWindows},
    window::WindowBuilder,
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};

fn decode<T: serde::de::DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v)
        .map_err(|_| "Проверьте поля и диапазоны значений. Не включайте пароли в JSON".into())
}
fn read(path: &Path) -> Result<Value> {
    let meta = fs::symlink_metadata(path).map_err(|_| "Не удалось прочитать файл")?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return Err("Нужен обычный файл JSON до 4 МиБ".into());
    }
    let text = fs::read_to_string(path).map_err(|_| "Ожидается UTF-8")?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| "Нужен корректный JSON без комментариев. Файл не изменён".into())
}
// Временный файл создаётся рядом с целевым. Неполная запись не затирает рабочие настройки.
fn write(path: &Path, data: &[u8]) -> Result<()> {
    if data.len() > 4 * 1024 * 1024 {
        return Err("Настройки больше 4 МиБ".into());
    }
    let tmp = path.with_file_name(format!("{}.tmp", uuid::Uuid::new_v4()));
    let mut f =
        fs::File::create_new(&tmp).map_err(|_| "Не удаётся создать файл рядом с выбранным")?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    if result.and_then(|_| fs::rename(&tmp, path)).is_err() {
        let _ = fs::remove_file(tmp);
        return Err("Не удалось заменить файл. Проверьте права на запись".into());
    }
    Ok(())
}
fn pretty<T: serde::Serialize>(data: &T) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(data).map_err(|_| "Ошибка JSON".into())
}

fn choose(owner: HWND, kind: &str) -> Result<Option<PathBuf>> {
    fn dialog(owner: HWND, kind: &str) -> windows::core::Result<PathBuf> {
        let (title, name) = match kind {
            "folder" => ("Выберите каталог", ""),
            "import" => ("Список баз JSON", ""),
            "sarif" => ("Отчёт bsl-analyzer · SARIF", ""),
            "junit" => ("Отчёт YAxUnit · JUnit XML", ""),
            "log" => ("Путь к журналу", "server.log"),
            "report" => ("Экспорт отобранных событий в новый файл", "events.json"),
            "bases" => ("Сохранить список баз", "bases.json"),
            "opencode" => ("Добавить или обновить сервер OpenCode", "opencode.json"),
            _ => ("Добавить или обновить сервер MCP", "mcp.json"),
        };
        // Диалог создаётся на потоке окна в STA. Строку оболочки освобождаем через COM.
        unsafe {
            let class = if name.is_empty() {
                &FileOpenDialog
            } else {
                &FileSaveDialog
            };
            let d: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
            let mut options =
                d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT;
            if kind == "folder" {
                options |= FOS_PICKFOLDERS;
            }
            d.SetOptions(options)?;
            d.SetTitle(&HSTRING::from(title))?;
            if !name.is_empty() {
                d.SetFileName(&HSTRING::from(name))?;
                d.SetDefaultExtension(&HSTRING::from(if kind == "log" { "log" } else { "json" }))?;
            }
            d.Show(Some(owner))?;
            let ptr = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = ptr.to_string();
            CoTaskMemFree(Some(ptr.0.cast()));
            Ok(path?.into())
        }
    }
    match dialog(owner, kind) {
        Ok(p) => Ok(Some(p)),
        Err(e) if e.code().0 as u32 == 0x800704c7 => Ok(None),
        Err(_) => Err("Не удалось открыть системный диалог".into()),
    }
}
fn confirm(owner: HWND, msg: &str) -> bool {
    // Только окно редактора может подтвердить замену существующего сервера.
    unsafe {
        MessageBoxW(
            Some(owner),
            &HSTRING::from(msg),
            &HSTRING::from("pim-1c-mcp"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}
struct Editor {
    dir: PathBuf,
    exe: PathBuf,
}
impl Editor {
    fn persist(&self, cfg: &Settings, plan: &config::Plan) -> Result<()> {
        if let Some((path, bytes)) = &plan.snapshot {
            if path.exists() {
                if fs::read(path).map_err(|_| "Не читается список баз")? != *bytes
                {
                    return Err("Сохранённый снимок баз изменён. Проверьте файл".into());
                }
            } else {
                write(path, bytes)?
            }
        }
        write(&self.dir.join("editor.json"), &pretty(cfg)?)
    }
    fn request(&self, owner: HWND, m: &Value) -> Result<Value> {
        let action = m["action"].as_str().unwrap_or("");
        let text = |k: &str| m[k].as_str().unwrap_or("");
        match action {
            "installed" => Ok(crate::launcher::list()),
            "manual" => Ok(
                json!({"tools":include_str!("../../TOOLS.md"),"guide":include_str!("manual.txt")}),
            ),
            "load" => {
                let p = self.dir.join("editor.json");
                let settings = if p.try_exists().map_err(|_| "Нет доступа к настройкам")?
                {
                    json!(decode::<Settings>(read(&p)?)?)
                } else {
                    Value::Null
                };
                Ok(
                    json!({"settings":settings,"exe":self.exe,"file":p,"version":env!("CARGO_PKG_VERSION"),"project":cfg!(feature="project"),"log":self.dir.join("server.log")}),
                )
            }
            "folder" | "log" | "sarif" | "junit" => Ok(json!(choose(owner, action)?)),
            "import" => {
                let Some(file) = choose(owner, "import")? else {
                    return Ok(Value::Null);
                };
                let bases: Vec<Base> = decode(read(&file)?)?;
                for b in &bases {
                    b.validate()?
                }
                Ok(json!(bases))
            }
            "secret" | "forget" => config::secret(
                &decode(m["base"].clone())?,
                text("password"),
                action == "forget",
            ),
            "preview" | "save" | "export" | "bases" => {
                let cfg: Settings = decode(m["settings"].clone())?;
                let plan = cfg.plan(&self.dir, &self.exe)?;
                if action == "preview" {
                    return Ok(plan.preview);
                }
                if action == "save" {
                    self.persist(&cfg, &plan)?;
                    return Ok(plan.preview);
                }
                let kind = if action == "bases" {
                    "bases"
                } else if plan.section == "mcp" {
                    "opencode"
                } else {
                    "mcp"
                };
                let Some(dest) = choose(owner, kind)? else {
                    return Ok(Value::Null);
                };
                if !dest
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                    || dest == self.dir.join("editor.json")
                    || dest
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with("bases-")
                        && dest.parent() == Some(&self.dir)
                {
                    return Err("Выберите отдельный файл с расширением .json".into());
                }
                let data = if action == "bases" {
                    if dest.exists() && !read(&dest)?.is_array() {
                        return Err(
                            "Для списка баз выберите отдельный JSON-массив. Файл не изменён".into(),
                        );
                    }
                    if cfg.bases.is_empty() {
                        return Err("Список баз пуст".into());
                    }
                    pretty(&cfg.export_bases()?)?
                } else {
                    let original = if dest.exists() {
                        read(&dest)?
                    } else {
                        json!({})
                    };
                    if original[&plan.section].get(&plan.name).is_some()
                        && !confirm(
                            owner,
                            &format!(
                                "Заменить параметры сервера «{}» в выбранном файле? Другие серверы останутся.",
                                plan.name
                            ),
                        )
                    {
                        return Ok(Value::Null);
                    }
                    pretty(&plan.merge(original)?)?
                };
                self.persist(&cfg, &plan)?;
                write(&dest, &data)?;
                Ok(json!(dest))
            }
            "events" | "report" => {
                let path = if text("log").is_empty() {
                    self.dir.join("server.log")
                } else {
                    PathBuf::from(text("log"))
                };
                let journal = Journal::new(path);
                let filter = Filter {
                    base: text("baseName").into(),
                    level: text("level").into(),
                    tool: text("tool").into(),
                    search: text("search").into(),
                };
                if action == "report" {
                    let Some(dest) = choose(owner, "report")? else {
                        return Ok(Value::Null);
                    };
                    journal.export(&filter, &dest)?;
                    return Ok(json!(dest));
                }
                let mut data = journal.page(&filter, m["offset"].as_u64().unwrap_or(0) as usize)?;
                for r in data["rows"].as_array_mut().ok_or("Ошибка чтения событий")?
                {
                    *r = json!({"time":r["time"],"level":r["level"],"tool":r["tool"],"base":r["base"],"ms":r["ms"],"detail":serde_json::to_string_pretty(r).map_err(|_|"Ошибка JSON")?})
                }
                Ok(data)
            }
            _ => Err("Неизвестная команда редактора".into()),
        }
    }
}
enum Message {
    Input(String),
    Reply(u64, Result<Value>),
}
fn answer(web: &wry::WebView, id: u64, res: Result<Value>) {
    let data = match res {
        Ok(v) => json!({"value":v}),
        Err(e) => json!({"error":e}),
    };
    let _ = web.evaluate_script(&format!("window.reply({id},{data})"));
}
pub fn run() -> Result<()> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Не найдена папка AppData")?)
        .join("pim-1c-mcp");
    // Продолжаем работать с существующим профилем и его снимками баз.
    let old = dir.with_file_name("mcp-1c-rust");
    let dir = if !dir
        .join("editor.json")
        .try_exists()
        .map_err(|_| "Нет доступа к профилю")?
        && old.join("editor.json").is_file()
    {
        old
    } else {
        dir
    };
    show(dir, false)
}
fn show(dir: PathBuf, test: bool) -> Result<()> {
    fs::create_dir_all(&dir).map_err(|_| "Нет доступа к папке настроек")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("editor.lock"))
        .map_err(|_| "Нет доступа к редактору")?;
    lock.try_lock()
        .map_err(|_| "Редактор настроек уже открыт")?;
    let editor = Editor {
        dir: dir.clone(),
        exe: std::env::current_exe().map_err(|_| "Не удалось определить путь к программе")?,
    };
    let mut builder = EventLoopBuilder::<Message>::with_user_event();
    #[cfg(test)]
    {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
    }
    let mut events = builder.build();
    let proxy = events.create_proxy();
    let ipc = proxy.clone();
    let window = WindowBuilder::new()
        .with_title(format!(
            "pim-1c-mcp {}  ·  {}  ·  Настройки",
            env!("CARGO_PKG_VERSION"),
            env!("MCP_BUILD_DATE")
        ))
        .with_inner_size(LogicalSize::new(1130., 770.))
        .with_min_inner_size(LogicalSize::new(800., 560.))
        .with_visible(!test)
        .build(&events)
        .map_err(|_| "Не удалось открыть окно")?;
    let owner = HWND(window.hwnd() as _);
    let mut context = wry::WebContext::new(Some(dir.join("WebView")));
    let html = include_str!("index.html")
        .replace("/*STYLE*/", include_str!("style.css"))
        .replace(
            "/*SCRIPT*/",
            &format!(
                "{}\n{}\n{}",
                include_str!("picker.js"),
                include_str!("manual.js"),
                include_str!("editor.js")
            ),
        );
    #[cfg(test)]
    let html = html.replace("/*WINDOW_TEST*/", include_str!("smoke.js"));
    let web = wry::WebViewBuilder::new_with_web_context(&mut context)
        // Один локальный origin для редактора. HTTP-сервер не запускается.
        .with_navigation_handler(|url|url=="http://mcpeditor.localhost/"||url=="https://mcpeditor.localhost/")
        .with_custom_protocol("mcpeditor".into(),move|_,_|wry::http::Response::builder().header("Content-Type","text/html; charset=utf-8").header("Cache-Control","no-store").body(html.clone().into_bytes().into()).unwrap())
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_incognito(true)
        .with_initialization_script(if test{r#"window.testMode=true; window.addEventListener('error',e=>window.chrome.webview.postMessage(JSON.stringify({action:'complete',error:e.message+' line '+e.lineno})))"#}else{"window.testMode=false"})
        .with_ipc_handler(move |req| {
            if req.uri().host()==Some("mcpeditor.localhost"){let _ = ipc.send_event(Message::Input(req.into_body()));}
        })
        .with_url("mcpeditor://localhost/")
        .build(&window)
        .map_err(|_| "Для редактора нужен Microsoft Edge WebView2 Runtime")?;
    let mut dirty = false;
    let mut outcome = Ok(());
    #[cfg(test)]
    if test {
        let p = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            let _ = p.send_event(Message::Input(
                r#"{"action":"complete","error":"Таймаут самопроверки редактора"}"#.into(),
            ));
        });
    }
    events.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !dirty || confirm(owner, "Закрыть без сохранения изменений?")
                {
                    *flow = ControlFlow::Exit
                }
            }
            Event::UserEvent(Message::Reply(id, res)) => answer(&web, id, res),
            Event::UserEvent(Message::Input(raw)) => {
                let Ok(m) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                let id = m["id"].as_u64().unwrap_or(0);
                match m["action"].as_str() {
                    Some("dirty") => dirty = m["value"] == true,
                    Some("close") => *flow = ControlFlow::Exit,
                    Some("complete") if test => {
                        if let Some(e) = m["error"].as_str() {
                            outcome = Err(e.into())
                        }
                        *flow = ControlFlow::Exit
                    }
                    Some("install") => {
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let _ = p.send_event(Message::Reply(id, crate::launcher::install(&m)));
                        });
                    }
                    Some("check") => {
                        // Медленная 1С не должна блокировать перерисовку и закрытие окна.
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let result = decode::<Base>(m["base"].clone())
                                .and_then(|b| b.check(m["password"].as_str().unwrap_or("").into()));
                            let _ = p.send_event(Message::Reply(id, result));
                        });
                    }
                    _ => answer(&web, id, editor.request(owner, &m)),
                }
            }
            _ => {}
        }
    });
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Открывает WebView2 для проверки окна редактора в Windows"]
    fn editor_window() {
        let dir = std::env::temp_dir().join(format!("mcp-gui-{}", uuid::Uuid::new_v4()));
        show(dir.clone(), true).unwrap();
        let saved = read(&dir.join("editor.json")).unwrap();
        assert_eq!(saved["bases"][0]["timeout"], 48);
        assert_eq!(saved["bases"][1]["name"], "Архив");
        assert!(
            fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("bases-"))
        );
    }
    #[test]
    #[ignore = "Проверяет временную запись в диспетчере учётных данных Windows"]
    fn editor_vault() {
        let mut row = json!({"name":"Test","base":"https://example.org/demo","user":"demo"});
        let value = uuid::Uuid::new_v4().to_string();
        let id = config::secret(&decode(row.clone()).unwrap(), &value, false).unwrap();
        row["credential"] = id.clone();
        let id = id.as_str().unwrap();
        let correct = read_password("https://example.org/demo", "demo", id);
        let wrong = read_password("http://example.org/demo", "demo", id);
        let loaded = open_bases(json!([row.clone()]), |_| None);
        config::secret(&decode(row).unwrap(), "", true).unwrap();
        assert!(correct.is_ok_and(|s| s == value));
        assert!(wrong.is_err());
        assert!(loaded.is_ok());
        assert!(read_password("https://example.org/demo", "demo", id).is_err())
    }
    #[test]
    fn export_keeps_other_servers_and_uses_no_password() {
        let cfg:Settings=decode(json!({"mode":"single","format":"standard","name":"demo","clean":true,"console":"normal","bases":[{"name":"Учебная","user":"reader","base":"https://example.org/demo","dump":"C:/Моя база/XML","credential":uuid::Uuid::new_v4().to_string()}]})).unwrap();
        let plan = cfg
            .plan(Path::new("C:/tmp"), Path::new("C:/Tools/pim-1c-mcp.exe"))
            .unwrap();
        let data = plan
            .merge(json!({"mcpServers":{"other":{"command":"abc"}},"other":true}))
            .unwrap();
        assert_eq!(data["mcpServers"]["other"]["command"], "abc");
        assert_eq!(data["other"], true);
        let args = data["mcpServers"]["demo"]["args"].as_array().unwrap();
        assert!(args.contains(&json!("C:/Моя база/XML")));
        assert!(!args.contains(&json!("--debug")));
        assert!(args.contains(&json!("--credential")));
        assert!(decode::<Base>(json!({"password":"not-a-real-password"})).is_err());
        assert!(plan.merge(json!({"mcpServers":"wrong"})).is_err());
    }
    #[test]
    fn manual_covers_cli() {
        let guide = include_str!("manual.txt");
        let parser = include_str!("../cli.rs");
        for flag in parser.split('"').filter(|s| {
            s.starts_with('-') && s.chars().all(|c| c == '-' || c.is_ascii_alphabetic())
        }) {
            assert!(
                guide.lines().any(|l| l
                    .split('|')
                    .next()
                    .unwrap()
                    .split([',', ' '])
                    .any(|word| word == flag)),
                "{flag}"
            );
        }
    }
    #[test]
    fn report_paths_are_local_to_selected_dump() {
        let tmp = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&tmp).unwrap();
        let file = tmp.join("report.sarif");
        fs::write(&file, b"{}").unwrap();
        let mut data = json!({"name":"test","mode":"single","format":"standard","console":"normal","memory_dir":tmp,"bases":[{"name":"A","dump":"D:/Demo","memory_id":"fixed","sarif":file,"junit":file}]});
        let generate = |v: Value| decode::<Settings>(v)?.plan(&tmp, Path::new("C:/mcp.exe"));
        let one = generate(data.clone()).unwrap();
        let args = one.preview["mcpServers"]["test"]["args"]
            .as_array()
            .unwrap();
        for arg in ["--sarif", "--junit", "--memory-id", "fixed"] {
            assert!(args.contains(&json!(arg)))
        }
        data["index_dir"] = json!("D:/Demo/Index");
        assert!(generate(data.clone()).is_err());
        data["index_dir"] = json!("D:/Index");
        data["mode"] = json!("multi");
        let many = generate(data).unwrap();
        let rows: Value = serde_json::from_slice(&many.snapshot.unwrap().1).unwrap();
        assert_eq!(rows[0]["memory_id"], "fixed");
        assert!(rows[0].get("sarif").is_none() && rows[0].get("junit").is_none());
        fs::remove_file(file).unwrap();
        fs::remove_dir(tmp).unwrap();
    }
    #[test]
    fn snapshots_and_debug_options() {
        let mut cfg:Settings=decode(json!({"mode":"multi","format":"vscode","name":"onec","console":"quiet","bases":[{"name":"A","base":"http://example.org/demo"}]})).unwrap();
        let generate = |s: &Settings| s.plan(Path::new("C:/test"), Path::new("C:/Tools/mcp.exe"));
        let first = generate(&cfg).unwrap();
        cfg.bases.push(cfg.bases[0].clone());
        assert!(generate(&cfg).is_err());
        let mut data = json!(cfg);
        data["bases"][1]["name"] = json!("B");
        data["debug"] = json!(true);
        data["bodies"] = json!(true);
        let cfg: Settings = decode(data).unwrap();
        let second = generate(&cfg).unwrap();
        let (p, bytes) = second.snapshot.unwrap();
        assert_ne!(p, first.snapshot.unwrap().0);
        let rows: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(open_bases(rows, |_| None).unwrap().bases.len(), 2);
        let args = second.preview["servers"]["onec"]["args"]
            .as_array()
            .unwrap();
        for arg in ["--debug-json", "--quiet", "--debug", "--bases"] {
            assert!(args.contains(&json!(arg)))
        }
    }
}
