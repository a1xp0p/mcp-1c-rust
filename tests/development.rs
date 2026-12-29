use base64::{Engine, engine::general_purpose::STANDARD};
use mcp_1c_rust::{Connection, Server, is_mutation};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use tokio::runtime::Runtime;

#[test]
fn generation_and_async() {
    let rt = Runtime::new().unwrap();
    let s = Server::default();
    let call = |n: &str, a| rt.block_on(s.call(n, a));
    let out=call("generate_bsl",json!({"name":"Чтение","mode":"query","query":"ВЫБРАТЬ \"А\"\nГДЕ Код=&Код","fields":["Код"]})).unwrap();
    let code = out["code"].as_str().unwrap();
    assert!(
        code.contains("\"\"А\"\"")
            && code.contains("|ГДЕ")
            && code.contains("УстановитьПараметр(\"Код\", Код)")
    );
    assert!(
        call(
            "generate_bsl",
            json!({"name":"A","mode":"function","fields":["Код","код"]})
        )
        .is_err()
    );
    let print = call(
        "generate_print_form",
        json!({"name":"Макет","fields":["Код"]}),
    )
    .unwrap();
    assert!(
        print["code"]
            .as_str()
            .unwrap()
            .contains("Область.Параметры.Код")
    );
    let source = "Процедура Тест()\n// Вопрос()\nА = \"Вопрос()\"; Б = Вопрос(\"Да?\", РежимДиалогаВопрос.ДаНет); Объект.Вопрос();\nКонецПроцедуры";
    let out = call("async_convert", json!({"code":source})).unwrap();
    assert_eq!(out["changes"], 1);
    let code = out["code"].as_str().unwrap();
    assert!(
        code.starts_with("Асинх Процедура")
            && code.contains("Ждать ВопросАсинх")
            && code.contains("Объект.Вопрос()")
    );
    assert_eq!(
        call("async_convert", json!({"code":code})).unwrap()["changes"],
        0
    );
    let out = call(
        "optimize_query",
        json!({"query":"ВЫБРАТЬ * ИЗ Справочник.Тест ГДЕ Имя ПОДОБНО \"%я\"","context":"loop"}),
    )
    .unwrap();
    assert_eq!(out["candidates"].as_array().unwrap().len(), 3);
}

#[test]
fn managed_properties() {
    let rt = Runtime::new().unwrap();
    let s = Server::default();
    let run = |xml: &str, mode: &str, old: &str, new: &str| {
        rt.block_on(s.call("managed_form_edit",json!({"content":xml,"mode":mode,"name":"Код","field":"DataPath","expected":old,"replacement":new})))
    };
    let xml = r#"<Form><InputField name="Код"></InputField></Form>"#;
    let added = run(xml, "add", "", "А&Б").unwrap();
    let text = added["content"].as_str().unwrap();
    assert!(text.contains("А&amp;Б"));
    assert!(run(text, "set", "А", "Б").is_err());
    let set = run(text, "set", "А&Б", "В").unwrap();
    assert_eq!(
        run(set["content"].as_str().unwrap(), "remove", "В", "").unwrap()["content"],
        xml
    );
}

#[test]
fn binary_form_round_trip() {
    let mut bytes = vec![0; 16];
    bytes[..4].copy_from_slice(&0x7fffffffu32.to_le_bytes());
    let mut header = vec![0; 20];
    header.extend("form".encode_utf16().flat_map(u16::to_le_bytes));
    let offsets = [59u32, 118, 0x7fffffff]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    for block in [&offsets[..], &header[..], b"{\"abc\"}"] {
        bytes.extend(format!("\r\n{0:08x} {0:08x} 7fffffff \r\n", block.len()).as_bytes());
        bytes.extend(block);
    }
    let rt = Runtime::new().unwrap();
    let s = Server::default();
    let run = |content: &str, old: &str, new: &str| {
        rt.block_on(s.call(
            "ordinary_form_edit",
            json!({"content":content,"expected":old,"replacement":new}),
        ))
    };
    let input = STANDARD.encode(&bytes);
    let edited = run(&input, "abc", "def").unwrap();
    assert_eq!(
        run(edited["content"].as_str().unwrap(), "def", "abc").unwrap()["content"],
        input
    );
    assert!(run(&input, "abc", "dd").is_err());
    bytes[47..51].fill(255);
    assert!(run(&STANDARD.encode(bytes), "abc", "def").is_err());
}

fn http(url: &str, mode: &str) -> Server {
    Server {
        online: Some(
            Connection::new(url, String::new(), String::new())
                .unwrap()
                .with_access(mode)
                .unwrap(),
        ),
        ..Default::default()
    }
}

#[test]
fn execution_is_per_base() {
    let rt = Runtime::new().unwrap();
    let url = "http://127.0.0.1:1";
    assert!(is_mutation("job_run") && is_mutation("execute_bsl") && is_mutation("job_cancel"));
    let mut server = Server::default();
    for mode in ["read_only", "full", "execute"] {
        server.bases.insert(mode.into(), http(url, mode));
    }
    let catalog = server.tools();
    let entry = |name: &str| catalog.iter().find(|t| t["name"] == name).unwrap();
    for name in [
        "job_run",
        "execute_bsl",
        "job_cancel",
        "job_history",
        "get_background_job",
        "list_background_jobs",
        "list_scheduled_jobs",
    ] {
        assert_eq!(
            entry(name)["inputSchema"]["properties"]["base"]["enum"],
            json!(["execute"])
        );
    }
    for mode in ["read_only", "full"] {
        let error = rt
            .block_on(server.call(
                "execute_bsl",
                json!({"base":mode,"confirm":true,"code":"1","mode":"eval"}),
            ))
            .unwrap_err();
        assert!(error.contains("недоступен"));
    }
    assert!(
        rt.block_on(server.call(
            "execute_bsl",
            json!({"base":"execute","confirm":false,"code":"1","mode":"eval"})
        ))
        .unwrap_err()
        .contains("confirm")
    );
    assert!(
        rt.block_on(server.call(
            "job_cancel",
            json!({"base":"execute","confirm":true,"job_id":"invalid"})
        ))
        .unwrap_err()
        .contains("UUID")
    );
    assert!(
        Connection::new("http://example.org", String::new(), String::new())
            .unwrap()
            .with_access("execute")
            .is_err()
    );
}

#[test]
fn execution_protocol() {
    let rt = Runtime::new().unwrap();
    for allowed in [false, true] {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = http(
            &format!("http://{}", socket.local_addr().unwrap()),
            "execute",
        );
        let peer = std::thread::spawn(move || {
            for route in ["GET /version ", "POST /execute "] {
                let (mut stream, _) = socket.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut headers).unwrap() > 0)
                }
                assert!(headers.starts_with(route));
                let body = if route.starts_with("GET") {
                    json!({"execute_protocol":"mcp-1c-rust/execute-1","can_execute":allowed})
                } else {
                    let headers = headers.to_ascii_lowercase();
                    assert!(headers.contains("x-mcp-access: execute"));
                    let len = headers
                        .lines()
                        .find_map(|s| s.strip_prefix("content-length: "))
                        .unwrap()
                        .parse()
                        .unwrap();
                    let mut data = vec![0; len];
                    reader.read_exact(&mut data).unwrap();
                    let args: Value = serde_json::from_slice(&data).unwrap();
                    assert_eq!(args["code"], "1+1");
                    assert_eq!(args["mode"], "eval");
                    json!({"result":2,"error":"","duration_ms":0})
                }
                .to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                if !allowed {
                    break;
                }
            }
        });
        let result = rt.block_on(server.call(
            "execute_bsl",
            json!({"code":"1+1","mode":"eval","confirm":true}),
        ));
        peer.join().unwrap();
        if allowed {
            assert_eq!(result.unwrap()["result"], 2)
        } else {
            assert!(result.unwrap_err().contains("execute-1"))
        }
    }
}
