use crate::diagnostics::{Filter, Journal};
#[cfg(all(windows, feature = "gui"))]
use crate::gui;
use crate::{Connection, Dump, Server, rpc};
use std::{
    env,
    io::{self, BufRead, Read, Write},
    path::Path,
};
pub fn run(skip: usize) -> Result<(), String> {
    #[cfg(all(windows, feature = "gui"))]
    if matches!(
        env::args().nth(skip).as_deref(),
        Some("--external-run" | "--external-build" | "--external-dump")
    ) {
        return crate::launcher::external(&env::args().skip(skip).collect::<Vec<_>>());
    }
    #[cfg(all(windows, feature = "gui"))]
    if env::args().nth(skip).as_deref() == Some("--dump-extensions") {
        let args: Vec<_> = env::args().skip(skip + 1).collect();
        if args.len() != 3 {
            return Err("--dump-extensions <платформа> <id базы> <новый каталог>".into());
        }
        println!(
            "{}",
            crate::launcher::dump_extensions(&args[0], &args[1], Path::new(&args[2]))?
        );
        return Ok(());
    }
    if env::args().nth(skip).as_deref() == Some("--export-docs") {
        let paths: Vec<_> = env::args_os().skip(skip + 1).collect();
        if paths.len() != 2 {
            return Err("--export-docs <выгрузка> <новый каталог>".into());
        }
        let count = Dump::open(Path::new(&paths[0]))?.export_docs(Path::new(&paths[1]))?;
        println!("Создано описаний: {count}");
        return Ok(());
    }
    // Только явный запуск редактора создаёт окно. Не перехватываем значения параметров stdio.
    #[cfg(all(windows, feature = "gui"))]
    if matches!(env::args().nth(skip).as_deref(), Some("-gui" | "--gui")) {
        if env::args_os().len() != skip + 1 {
            return Err("Запускайте -gui отдельно".into());
        }
        return gui::run();
    }
    #[cfg(all(windows, feature = "gui"))]
    let mut credential = String::new();
    let mut password_env = String::new();
    #[cfg(feature = "project")]
    let mut project = String::new();
    let (mut debug, mut bodies, mut verbose, mut quiet) = (false, false, false, false);
    let mut log_file = String::new();
    let mut export = String::new();
    let mut filter = Filter::default();
    let mut bases = String::new();
    let mut memory_dir = String::new();
    let mut memory_id = String::new();
    let mut memory_write = false;
    let mut memory_keys = std::collections::BTreeMap::new();
    let mut epf = String::new();
    let mut args = env::args().skip(skip);
    let clean = env::args().any(|a| a == "--no-mcp-env");
    let setting = |k: &str| {
        if clean {
            String::new()
        } else {
            env::var(k).unwrap_or_default()
        }
    };
    let mut timeout = setting("MCP_1C_REQUEST_TIMEOUT");
    let mut size = setting("MCP_1C_MAX_RESPONSE_SIZE");
    let mut access = String::new();
    let mut base = setting("MCP_1C_BASE_URL");
    let mut user = setting("MCP_1C_USER");
    let mut sarif = String::new();
    let mut junit = String::new();
    let mut index_dir = setting("MCP_1C_INDEX_DIR");
    let mut dump = setting("MCP_1C_DUMP");
    while let Some(k) = args.next() {
        let slot = match k.as_str() {
            "--stdio" | "--no-mcp-env" => continue,
            "--debug" => {
                debug = true;
                continue;
            }
            "--debug-json" => {
                bodies = true;
                continue;
            }
            "--verbose" => {
                verbose = true;
                continue;
            }
            "--quiet" => {
                quiet = true;
                continue;
            }
            "--log-file" => &mut log_file,
            "--export-log" => &mut export,
            "--log-base" => &mut filter.base,
            "--log-tool" => &mut filter.tool,
            "--log-level" => &mut filter.level,
            "--log-search" => &mut filter.search,
            "--bases" => &mut bases,
            "--epf-port" => &mut epf,
            #[cfg(feature = "project")]
            "--project-root" => &mut project,
            "--request-timeout" => &mut timeout,
            "--max-response-size" => &mut size,
            "--access" => &mut access,
            "--base" => &mut base,
            "--password-env" => &mut password_env,
            #[cfg(all(windows, feature = "gui"))]
            "--credential" => &mut credential,
            "--user" => &mut user,
            "--memory-dir" => &mut memory_dir,
            "--memory-id" => &mut memory_id,
            "--memory-write" => {
                memory_write = true;
                continue;
            }
            "--sarif" => &mut sarif,
            "--junit" => &mut junit,
            "--index-dir" => &mut index_dir,
            "--dump" => &mut dump,
            "--help" | "-h" => {
                crate::help::help();
                return Ok(());
            }
            "--license" => {
                println!("{}", crate::LICENSE);
                return Ok(());
            }
            "--version" => {
                println!("mcp-1c-rust {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            #[cfg(all(windows, feature = "gui"))]
            "--list-bases" => {
                println!("{}", crate::launcher::list());
                return Ok(());
            }
            _ => return Err("Проверьте параметры --help".into()),
        };
        *slot = args.next().ok_or("Пропущено значение")?;
    }
    // При выключенной диагностике не создаём каталог и файл.
    let path = if log_file.is_empty() {
        env::var_os("LOCALAPPDATA")
            .or_else(|| env::var_os("XDG_CACHE_HOME"))
            .map(std::path::PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))
            .unwrap_or_default()
            .join("mcp-1c-rust")
            .join("server.log")
    } else {
        log_file.into()
    };
    let journal = Journal::new(path);
    if !export.is_empty() {
        journal.export(&filter, Path::new(&export))?;
        return Ok(());
    }
    if bodies && !debug {
        return Err("Для --debug-json требуется --debug".into());
    }
    if [&filter.base, &filter.tool, &filter.level, &filter.search]
        .iter()
        .any(|s| !s.is_empty())
    {
        return Err("Для фильтра укажите --export-log".into());
    }
    journal.configure(debug, bodies, verbose, quiet)?;
    if !access.is_empty() && base.is_empty() {
        return Err("--access требует --base. Для --bases укажите access в каждой записи".into());
    }
    let mut server = Server::default();
    if !bases.is_empty() {
        if !base.is_empty() || !dump.is_empty() || !epf.is_empty() {
            return Err("Для --bases уберите одиночное подключение".into());
        }
        #[cfg(feature = "project")]
        if !project.is_empty() {
            return Err("Запись в проект недоступна с --bases".into());
        }
        let config =
            std::fs::read_to_string(bases).map_err(|_| "Не удалось прочитать список баз")?;
        let mut rows: serde_json::Value =
            serde_json::from_str(config.trim_start_matches('\u{feff}'))
                .map_err(|_| "Ошибка JSON подключений")?;
        // При переименовании базы можно сохранить ключ заметок независимо от имени подключения.
        let mut used = std::collections::BTreeSet::new();
        for row in rows.as_array_mut().ok_or("Ожидается список баз")? {
            let name = row["name"]
                .as_str()
                .ok_or("Укажите имя базы")?
                .trim()
                .to_owned();
            let id = match row.as_object_mut().unwrap().remove("memory_id") {
                Some(v) => v
                    .as_str()
                    .ok_or("Укажите строковый memory_id")?
                    .trim()
                    .to_owned(),
                None => name.clone(),
            };
            if id.is_empty() || !used.insert(id.clone()) {
                return Err("Укажите уникальные ключи памяти".into());
            }
            memory_keys.insert(name, id);
        }
        let lookup = |key: &str| if clean { None } else { env::var(key).ok() };
        #[cfg(all(windows, feature = "gui"))]
        {
            server = gui::open_bases(rows, lookup)?;
        }
        #[cfg(not(all(windows, feature = "gui")))]
        {
            server = Server::from_bases(&rows, lookup)?;
        }
    }
    if !epf.is_empty() {
        if !base.is_empty() {
            return Err("Выберите HTTP или EPF".into());
        }
        let (bridge, port, code) =
            crate::epf::Bridge::start(epf.parse().map_err(|_| "Проверьте порт EPF")?)?;
        if !std::io::IsTerminal::is_terminal(&io::stderr()) {
            return Err("Для показа одноразового кода EPF нужен локальный терминал".into());
        }
        eprintln!("MCPConnector.epf · порт {port} · одноразовый код на 5 минут {code}");
        server.online = Some(Connection::local(bridge)?)
    }
    if !base.is_empty() {
        let pass = if password_env.is_empty() {
            setting("MCP_1C_PASSWORD")
        } else {
            if clean
                || !password_env.starts_with("MCP_1C_PASSWORD_")
                || !password_env
                    .chars()
                    .all(|c| c == '_' || c.is_ascii_alphanumeric())
            {
                return Err("Проверьте переменную пароля MCP_1C_PASSWORD_…".into());
            }
            env::var(&password_env).map_err(|_| "Нет пароля в окружении")?
        };
        #[cfg(all(windows, feature = "gui"))]
        let pass = if credential.is_empty() {
            pass
        } else {
            gui::read_password(&base, &user, &credential)?
        };
        server.online = Some(
            Connection::with_limits(
                &base,
                user,
                pass,
                if timeout.is_empty() {
                    30
                } else {
                    timeout.parse().map_err(|_| "Проверьте таймаут")?
                },
                if size.is_empty() {
                    16
                } else {
                    size.parse().map_err(|_| "Проверьте размер ответа")?
                },
            )?
            .with_access(if access.is_empty() {
                "read_only"
            } else {
                &access
            })?,
        )
    }
    if !dump.is_empty() {
        server.dump = Some(Dump::open(Path::new(&dump))?)
    }
    #[cfg(feature = "project")]
    if !project.is_empty() {
        server.project = Some(crate::project::Project::open(Path::new(&project))?)
    }
    if !index_dir.is_empty() {
        let configure = |s: &mut Server| {
            if let Some(d) = s.dump.take() {
                s.dump = Some(d.with_index(Path::new(&index_dir)))
            }
        };
        configure(&mut server);
        for s in server.bases.values_mut() {
            configure(s)
        }
    }
    if !sarif.is_empty() || !junit.is_empty() {
        let d = server
            .dump
            .as_mut()
            .ok_or("Для отчётов укажите --dump одной базы")?;
        d.6 = crate::reports::Reports::open(&sarif, &junit)?;
    }
    if !memory_dir.is_empty() {
        if server.bases.is_empty() {
            server.memory = Some(crate::memory::Store::open(
                Path::new(&memory_dir),
                &memory_id,
                memory_write,
            )?);
        } else {
            if !memory_id.is_empty() {
                return Err("С --bases память разделяется по уникальному имени базы".into());
            }
            for (name, base) in &mut server.bases {
                base.memory = Some(crate::memory::Store::open(
                    Path::new(&memory_dir),
                    &memory_keys[name],
                    memory_write,
                )?)
            }
        }
    } else if memory_write || !memory_id.is_empty() {
        return Err("Укажите --memory-dir".into());
    }
    server.journal = journal;
    server.label = "default".into();
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    loop {
        // Ограничиваем память на один запрос независимо от длины входного потока.
        let mut line = vec![];
        let size = input
            .by_ref()
            .take(2_097_153)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if size == 0 {
            break;
        }
        if size > 2_097_152 {
            return Err("Запрос больше 2 МиБ".into());
        }
        let response = match serde_json::from_slice::<serde_json::Value>(&line) {
            Ok(msg) => {
                let method = match msg.get("method").and_then(serde_json::Value::as_str) {
                    Some("tools/call") => None,
                    Some("initialize") => Some("initialize"),
                    Some("tools/list") => Some("tools/list"),
                    Some("ping") => Some("ping"),
                    Some("prompts/list") => Some("prompts/list"),
                    Some("prompts/get") => Some("prompts/get"),
                    _ => Some("rpc"),
                };
                let response = rt.block_on(rpc::handle(&server, msg));
                if let Some(method) = method
                    && let Some(reply) = &response
                {
                    server
                        .journal
                        .protocol(method, reply.get("error").is_none())
                }
                response
            }
            Err(_) => {
                server.journal.protocol("parse", false);
                Some(
                    serde_json::json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
                )
            }
        };
        if let Some(v) = response {
            writeln!(out, "{v}")
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?
        }
    }
    Ok(())
}
