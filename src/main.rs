use mcp_1c_rust::{Connection, Dump, Server, rpc};
use std::{
    env,
    io::{self, BufRead, Read, Write},
    path::Path,
};
fn main() -> Result<(), String> {
    #[cfg(feature = "project")]
    let mut project = String::new();
    let mut epf = String::new();
    let mut args = env::args().skip(1);
    let clean = env::args().any(|a| a == "--no-mcp-env");
    let setting = |k: &str| {
        if clean {
            String::new()
        } else {
            env::var(k).unwrap_or_default()
        }
    };
    let mut base = setting("MCP_1C_BASE_URL");
    let mut user = setting("MCP_1C_USER");
    let mut dump = setting("MCP_1C_DUMP");
    while let Some(k) = args.next() {
        let slot = match k.as_str() {
            "--stdio" | "--no-mcp-env" => continue,
            "--epf-port" => &mut epf,
            #[cfg(feature = "project")]
            "--project-root" => &mut project,
            "--base" => &mut base,
            "--user" => &mut user,
            "--dump" => &mut dump,
            "--help" => {
                println!(
                    "mcp-1c-rust --stdio [--no-mcp-env] [--base URL --user USER | --epf-port 0] [--dump DIR] [--project-root DIR (feature project)]  (MCP_1C_PASSWORD)"
                );
                return Ok(());
            }
            _ => return Err("Проверьте параметры --help".into()),
        };
        *slot = args.next().ok_or("Пропущено значение")?;
    }
    let mut server = Server::default();
    if !epf.is_empty() {
        if !base.is_empty() {
            return Err("Выберите HTTP или EPF".into());
        }
        let (bridge, port, code) =
            mcp_1c_rust::epf::Bridge::start(epf.parse().map_err(|_| "Проверьте порт EPF")?)?;
        if !std::io::IsTerminal::is_terminal(&io::stderr()) {
            return Err("Для показа одноразового кода EPF нужен локальный терминал".into());
        }
        eprintln!("MCPConnector.epf · порт {port} · одноразовый код на 5 минут {code}");
        server.online = Some(Connection::local(bridge)?)
    }
    if !base.is_empty() {
        server.online = Some(Connection::new(&base, user, setting("MCP_1C_PASSWORD"))?)
    }
    if !dump.is_empty() {
        server.dump = Some(Dump::open(Path::new(&dump))?)
    }
    #[cfg(feature = "project")]
    if !project.is_empty() {
        server.project = Some(mcp_1c_rust::project::Project::open(Path::new(&project))?)
    }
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
        let response = match serde_json::from_slice(&line) {
            Ok(msg) => rt.block_on(rpc::handle(&server, msg)),
            Err(_) => Some(
                serde_json::json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(v) = response {
            writeln!(out, "{v}")
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?
        }
    }
    Ok(())
}
