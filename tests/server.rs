use mcp_1c_rust::{Connection, Dump, Server};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::PathBuf,
    process::{Command, Stdio},
};
use tokio::runtime::Runtime;

// У каждого теста свой каталог только с вымышленными данными.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mcp-rust-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn put(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
#[test]
fn stdio_protocol() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-1c-rust"))
        .arg("--stdio")
        .env_remove("MCP_1C_BASE_URL")
        .env_remove("MCP_1C_DUMP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "bad").unwrap();
    for msg in [
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":"a","method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bsl_syntax_help","arguments":{"query":"strlen"}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"execute_query"}}),
    ] {
        writeln!(stdin, "{msg}").unwrap()
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let lines: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(lines[2]["id"], "a");
    assert!(lines[3].to_string().contains("СтрДлина"));
    assert_eq!(lines[4]["result"]["isError"], true);
}
#[test]
fn http_contract() {
    let dir = Folder::new("log");
    let journal = mcp_1c_rust::diagnostics::Journal::new(dir.0.join("server.log"));
    journal.configure(true, true, false, false).unwrap();
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/hs/mcp-1c/", socket.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        for (endpoint, response) in [
            ("GET /hs/mcp-1c/configuration", r#"{"name":"Demo"}"#),
            (
                "POST /hs/mcp-1c/query",
                r#"{"rows":[[12345678901234567890.123]]}"#,
            ),
        ] {
            let (mut stream, _) = socket.accept().unwrap();
            let mut input = BufReader::new(&stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(input.read_line(&mut headers).unwrap() > 0)
            }
            assert!(headers.starts_with(endpoint));
            assert!(headers.to_lowercase().contains("authorization: basic "));
            if endpoint.starts_with("POST") {
                let n = headers
                    .to_lowercase()
                    .lines()
                    .find_map(|s| {
                        s.strip_prefix("content-length: ")
                            .map(|v| v.parse::<usize>().unwrap())
                    })
                    .unwrap();
                let mut bytes = vec![0; n];
                input.read_exact(&mut bytes).unwrap();
                let body: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(body["limit"], 100);
                assert_eq!(body["parameters"]["x"], 5)
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap()
        }
    });
    let rt = Runtime::new().unwrap();
    let server = Server {
        journal: journal.clone(),
        label: "Example".into(),
        online: Some(Connection::new(&url, "demo".into(), "demo".into()).unwrap()),
        ..Default::default()
    };
    rt.block_on(async {
        assert_eq!(
            server
                .call("get_configuration_info", json!({}))
                .await
                .unwrap()["name"],
            "Demo"
        );
        let result = server
            .call(
                "execute_query",
                json!({"query":"ВЫБРАТЬ &x","parameters":{"x":5}}),
            )
            .await
            .unwrap();
        assert_eq!(result["rows"][0][0].to_string(), "12345678901234567890.123");
        let page = journal
            .page(
                &mcp_1c_rust::diagnostics::Filter {
                    level: "INFO".into(),
                    tool: "execute_query".into(),
                    base: "Example".into(),
                    ..Default::default()
                },
                0,
            )
            .unwrap();
        assert_eq!(page["total"], 1);
        let row = &page["rows"][0];
        assert_eq!(row["status"], 200);
        assert_eq!(row["method"], "POST");
        assert_eq!(row["route"], "/query");
        assert_eq!(row["http_request"]["limit"], 100);
        assert_eq!(row["http_response"], result);
        assert!(!page.to_string().contains("Authorization"));
    });
    peer.join().unwrap()
}
#[test]
fn remote_http_and_https() {
    // Только формируем подключения к учебным адресам, без сетевых запросов.
    for url in [
        "http://server-1c:8080/demo/hs/mcp-1c",
        "http://192.0.2.1/demo",
        "http://[2001:db8::1]/demo",
        "https://example.org/demo",
    ] {
        assert_eq!(Connection::endpoint(url).unwrap().as_str(), url);
        assert!(Connection::new(url, String::new(), String::new()).is_ok());
    }
}
#[test]
fn reject_unsafe_input() {
    for s in [
        "ftp://example.org",
        "http://user:pass@example.org",
        "http://example.org/?key=x",
        "http://example.org/#part",
        "https://user:pass@example.org",
        "https://example.org/?key=x",
        "file:///tmp",
    ] {
        assert!(Connection::endpoint(s).is_err())
    }
    let server = Server {
        online: Some(Connection::new("http://localhost:1", String::new(), String::new()).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async {
        for args in [
            json!({"query":"DELETE"}),
            json!({"query":"SELECT 1; SELECT 2"}),
            json!({"query":"SELECT 1","limit":0}),
            json!({"query":"SELECT 1","url":"other"}),
        ] {
            assert!(
                !server
                    .call("execute_query", args)
                    .await
                    .unwrap_err()
                    .contains("недоступен")
            )
        }
    })
}
#[test]
fn xml_and_search() {
    let f = Folder::new("xml");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Demo</Name></Properties><ChildObjects><Catalog>Items</Catalog></ChildObjects></Configuration></MetaDataObject>");
    f.put("Catalogs/Items.xml","<MetaDataObject><Catalog><Properties><Name>Items</Name></Properties><ChildObjects><Attribute><Properties><Name>Price</Name></Properties></Attribute></ChildObjects></Catalog></MetaDataObject>");
    f.put(
        "Catalogs/Items/Forms/Card/Ext/Form.xml",
        r#"<Form><InputField name="Price"/></Form>"#,
    );
    f.put("Catalogs/Items/Ext/Module.bsl", "example\nпример\nПример");
    let server = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async {
        assert_eq!(
            server.call("get_metadata_tree", json!({})).await.unwrap()["Catalog"],
            1
        );
        let args = json!({"object_type":"Catalog","object_name":"Items"});
        assert_eq!(
            server
                .call("get_object_structure", args.clone())
                .await
                .unwrap()["fields"][0]["name"],
            "Price"
        );
        assert_eq!(
            server.call("get_form_structure", args).await.unwrap()[0]["form"],
            "Card"
        );
        assert_eq!(
            server
                .call(
                    "search_code",
                    json!({"mode":"exact","query":"пример","offset":1})
                )
                .await
                .unwrap()["rows"][0]["line"],
            3
        );
        assert!(
            server
                .call("execute_query", json!({"query":"SELECT 1"}))
                .await
                .is_err()
        );
    })
}
#[cfg(feature = "project")]
#[test]
fn isolated_writes() {
    let f = Folder::new("project");
    f.put("a.xsd", "<schema/>");
    let server = Server {
        project: Some(mcp_1c_rust::project::Project::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async {
        let args = json!({"version":"1","manifest_path":"a.json","xsd_path":"a.xsd"});
        server.call("register_schema", args.clone()).await.unwrap();
        assert!(server.call("register_schema", args).await.is_err());
        assert!(
            server
                .call(
                    "register_schema",
                    json!({"version":"1","manifest_path":"../other.json","xsd_path":"a.xsd"})
                )
                .await
                .is_err()
        );
        image::RgbaImage::new(32, 32)
            .save(f.0.join("a.png"))
            .unwrap();
        server
            .call(
                "image_grid",
                json!({"input_path":"a.png","output_path":"grid.png","spacing":16}),
            )
            .await
            .unwrap();
        assert_eq!(
            image::image_dimensions(f.0.join("grid.png")).unwrap(),
            (80, 56)
        );
    })
}

#[cfg(feature = "project")]
#[test]
fn help_requires_matching_tree() {
    use sha2::{Digest, Sha256};
    let hash = |data: &str| {
        Sha256::digest(data.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let f = Folder::new("help");
    let xml = "<MetaDataObject><ExternalReport/></MetaDataObject>";
    f.put("Demo.xml", xml);
    fs::create_dir(f.0.join("Demo")).unwrap();
    let server = Server {
        project: Some(mcp_1c_rust::project::Project::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async{
 let mut args=json!({"manifest_path":"Demo.xml","expected_source_sha256":"wrong","language":"ru","mode":"patch","content":"<demo>"});
 assert!(server.call("help_add",args.clone()).await.is_err());
 assert!(!f.0.join("Demo/Ext").exists());
 args["expected_source_sha256"]=json!(hash(&format!("Demo.xml\0{}\n",hash(xml))));
 server.call("help_add",args).await.unwrap();
 assert!(fs::read_to_string(f.0.join("Demo/Ext/Help/ru.html")).unwrap().contains("&lt;demo&gt;"));
 })
}

#[test]
fn ranking_and_method_scope() {
    let f = Folder::new("rank");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Demo</Name></Properties></Configuration></MetaDataObject>");
    f.put("Documents/Demo/Ext/ObjectModule.bsl","Procedure One()\nalpha\nEndProcedure\nProcedure Two()\nbeta\nEndProcedure\nProcedure Three()\nalpha beta СтрДлина\nEndProcedure");
    let server = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async {
        let hits = server
            .call(
                "search_code",
                json!({"query":"StrLen","category":"Документ"}),
            )
            .await
            .unwrap();
        assert_eq!(hits["rows"][0]["method"], "Three");
        let hits = server
            .call(
                "search_code",
                json!({"mode":"all_of","terms":["alpha","beta"]}),
            )
            .await
            .unwrap();
        assert_eq!(hits["rows"].as_array().unwrap().len(), 1);
        assert_eq!(hits["rows"][0]["method"], "Three");
        let prompts = mcp_1c_rust::rpc::handle(
            &server,
            json!({"jsonrpc":"2.0","id":9,"method":"prompts/list"}),
        )
        .await
        .unwrap();
        assert_eq!(prompts["result"]["prompts"].as_array().unwrap().len(), 27);
    });
}

#[test]
fn epf_pair_poll_result() {
    let (bridge, port, code) = mcp_1c_rust::epf::Bridge::start(0).unwrap();
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap();
        let post = |path: &str, key: &str, b: Value| {
            client
                .post(format!("http://127.0.0.1:{port}/{path}"))
                .bearer_auth(key)
                .json(&b)
                .send()
        };
        // Клиент может открыть соединение задолго до отправки заголовков.
 let mut delayed=std::net::TcpStream::connect(("127.0.0.1",port)).unwrap();
 std::thread::sleep(std::time::Duration::from_millis(100));
 write!(delayed,"POST /pair HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer invalid\r\nContent-Length: 2\r\n\r\n").unwrap();
 std::thread::sleep(std::time::Duration::from_millis(100));
 delayed.write_all(b"{}").unwrap();
 let mut reply=String::new();
 delayed.read_to_string(&mut reply).unwrap();
 assert!(reply.starts_with("HTTP/1.1 401"));
 let pair = json!({"identity":"demo","protocol":1});
        assert_eq!(
            post("pair", "invalid", pair.clone())
                .await
                .unwrap()
                .status(),
            401
        );
        let session: Value = post("pair", &code, pair.clone())
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let key = session["session"].as_str().unwrap();
        assert_eq!(post("pair", &code, pair).await.unwrap().status(), 401);
        assert_eq!(
            post("poll", key, json!({"identity":"other"}))
                .await
                .unwrap()
                .status(),
            409
        );
        let server = Server {
            online: Some(Connection::local(bridge.clone()).unwrap()),
            ..Default::default()
        };
        let task =
            tokio::spawn(async move { server.call("get_configuration_info", json!({})).await });
        let mut id = None;
        for _ in 0..10 {
            let response = post("poll", key, json!({"identity":"demo"})).await.unwrap();
            if response.status() == 200 {
                let job: Value = response.json().await.unwrap();
                assert_eq!(job["capability"], "community.configuration");
                id = Some(job["id"].as_str().unwrap().to_owned());
                break;
            }
        }
        let path = format!("result/{}", id.unwrap());
        let reply = json!({"identity":"demo","status":200,"body":{"name":"Sample"}});
        assert_eq!(post(&path, key, reply.clone()).await.unwrap().status(), 204);
        assert_eq!(task.await.unwrap().unwrap()["name"], "Sample");
        assert_eq!(post(&path, key, reply).await.unwrap().status(), 409);
        bridge.close();
        assert!(!bridge.paired())
    });
}

#[test]
fn metadata_detail_pages() {
    let f = Folder::new("details");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Test</Name></Properties></Configuration></MetaDataObject>");
    for (kind, name) in [
        ("Catalog", "Demo"),
        ("ExchangePlan", "Plan"),
        ("ScheduledJob", "Job"),
    ] {
        f.put(&format!("{kind}s/{name}.xml"),&format!("<MetaDataObject><{kind}><Properties><Name>{name}</Name></Properties></{kind}></MetaDataObject>"))
    }
    f.put("Catalogs/Demo/Ext/Predefined.xml","<PredefinedData><Item><Name>A</Name><ChildItems><Item><Name>B</Name></Item></ChildItems></Item></PredefinedData>");
    f.put("ExchangePlans/Plan/Ext/Content.xml","<ExchangePlanContent><Item><Metadata>Catalog.Demo</Metadata><AutoRecord>Allow</AutoRecord></Item></ExchangePlanContent>");
    f.put(
        "ScheduledJobs/Job/Ext/Schedule.xml",
        "<JobSchedule><Schedule BeginTime='08:00:00'/></JobSchedule>",
    );
    let server = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async{
 let obj=server.call("metadata_summary",json!({"kind":"object","object_type":"Справочник","name":"Demo","predefined_offset":1,"predefined_limit":1})).await.unwrap();
 assert_eq!(obj["predefined"]["total"],2);
 assert_eq!(obj["predefined"]["items"][0]["parent"],"A");
 let plan=server.call("metadata_summary",json!({"kind":"object","object_type":"ExchangePlan","name":"Plan"})).await.unwrap();
 assert_eq!(plan["exchange_content"]["items"][0]["metadata"],"Catalog.Demo");
 let job=server.call("metadata_summary",json!({"kind":"object","object_type":"ScheduledJob","name":"Job"})).await.unwrap();
 assert_eq!(job["schedule"]["properties"][0]["value"],"08:00:00");
 })
}

#[test]
fn nested_extensions_and_form_details() {
    let f = Folder::new("extensions");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Demo</Name></Properties></Configuration></MetaDataObject>");
    f.put("Catalogs/Goods.xml","<MetaDataObject><Catalog><Properties><Name>Goods</Name></Properties></Catalog></MetaDataObject>");
    for path in ["wrapper/team/one", "wrapper/team/one/nested"] {
        f.put(&format!("{path}/Configuration.xml"),"<MetaDataObject><Configuration><Properties><Name>Addon</Name><ObjectBelonging>Adopted</ObjectBelonging></Properties><ChildObjects><Catalog>Goods</Catalog></ChildObjects></Configuration></MetaDataObject>");
        f.put(&format!("{path}/Catalogs/Goods/Ext/Module.bsl"), "marker");
        f.put(&format!("{path}/Catalogs/Goods.xml"),r#"<MetaDataObject><Catalog><Properties><Name>Goods</Name></Properties><ChildObjects><TabularSection><Properties><Name>Prices</Name></Properties><ChildObjects><Attribute><Properties><Name>Price</Name><Type><Type>xs:decimal</Type><NumberQualifiers><Digits>8</Digits></NumberQualifiers></Type></Properties></Attribute></ChildObjects></TabularSection></ChildObjects></Catalog></MetaDataObject>"#);
    }
    f.put("wrapper/team/one/Catalogs/Goods/Forms/Card/Ext/Form.xml",r#"<Form><ChildItems><UsualGroup name="Main"><ChildItems><InputField name="Amount"><DataPath>Object.Amount</DataPath><Events><Event name="OnChange" callType="After">Changed</Event></Events></InputField></ChildItems></UsualGroup></ChildItems><Attributes><Attribute name="Object"><Type><Type>cfg:Catalog.Goods</Type></Type></Attribute></Attributes><Commands><Command name="Save"><Action>SaveAction</Action></Command></Commands></Form>"#);
    let server = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    Runtime::new().unwrap().block_on(async {
        let entries = server.call("list_extensions", json!({})).await.unwrap();
        assert_eq!(entries.as_array().unwrap().len(), 2);
        let key = "Addon@/wrapper/team/one";
        assert_eq!(entries[0]["extension"], key);
        assert!(
            server
                .call("get_metadata_tree", json!({"extension":"Addon"}))
                .await
                .is_err()
        );
        let hits = server
            .call("search_code", json!({"query":"marker","namespace":"ext"}))
            .await
            .unwrap();
        assert_eq!(hits["rows"].as_array().unwrap().len(), 2);
        assert_ne!(hits["rows"][0]["extension"], hits["rows"][1]["extension"]);
        let hits = server
            .call(
                "search_code",
                json!({"query":"marker","extension":key,"mode":"exact"}),
            )
            .await
            .unwrap();
        assert_eq!(hits["rows"].as_array().unwrap().len(), 1);
        let args = json!({"object_type":"Catalog","object_name":"Goods","extension":key});
        let form = server
            .call("get_form_structure", args.clone())
            .await
            .unwrap();
        assert_eq!(form[0]["elements"][1]["parent"], "Main");
        assert_eq!(form[0]["events"][0]["call_type"], "After");
        assert_eq!(form[0]["events"][0]["owner"], "Amount");
        assert_eq!(form[0]["commands"][0]["action"], "SaveAction");
        assert_eq!(form[0]["attributes"][0]["types"][0], "cfg:Catalog.Goods");
        let mut page = args.clone();
        page["section"] = json!("elements");
        page["offset"] = json!(1);
        page["limit"] = json!(1);
        let result = server.call("get_form_structure", page).await.unwrap();
        assert_eq!(result[0]["elements"], json!([form[0]["elements"][1]]));
        assert_eq!(
            result[0]["total"],
            form[0]["elements"].as_array().unwrap().len()
        );
        let obj = server.call("get_object_structure", args).await.unwrap();
        assert_eq!(
            obj["tabularParts"][0]["attributes"][0]["qualifiers"]["NumberQualifiers"]["Digits"],
            "8"
        );
        assert_eq!(
            server
                .call(
                    "get_object_structure",
                    json!({"object_type":"Catalog","object_name":"Goods"})
                )
                .await
                .unwrap()["fields"],
            json!([])
        );
    })
}

#[test]
fn hybrid_and_named_sources() {
    let f = Folder::new("hybrid");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Offline</Name></Properties></Configuration></MetaDataObject>");
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = socket.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut head).unwrap() > 0)
        }
        assert!(head.starts_with("GET /configuration "));
        let body = r#"{"name":"Online"}"#;
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    });
    let s = Server::from_bases(
        &json!([{"name":"Live","base":url,"dump":f.0},{"name":"Copy","dump":f.0}]),
        |_| None,
    )
    .unwrap();
    Runtime::new().unwrap().block_on(async {
        assert!(s.call("get_configuration_info", json!({})).await.is_err());
        assert_eq!(
            s.call("get_configuration_info", json!({"base":"Live"}))
                .await
                .unwrap()["name"],
            "Online"
        );
        assert_eq!(
            s.call("metadata_summary", json!({"base":"Live"}))
                .await
                .unwrap()["configuration"]["name"],
            "Offline"
        );
        assert_eq!(
            s.call("get_configuration_info", json!({"base":"Copy"}))
                .await
                .unwrap()["name"],
            "Offline"
        );
        assert!(
            s.call("execute_query", json!({"base":"Copy","query":"SELECT 1"}))
                .await
                .is_err()
        );
    });
    peer.join().unwrap()
}

#[test]
fn http_limits() {
    assert!(
        Connection::with_limits("http://localhost", String::new(), String::new(), 0, 1).is_err()
    );
    assert!(
        Connection::with_limits("http://localhost", String::new(), String::new(), 1, 513).is_err()
    );
    let rt = Runtime::new().unwrap();
    for timeout in [true, false] {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", socket.local_addr().unwrap());
        let peer = std::thread::spawn(move || {
            let (mut stream, _) = socket.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0)
            }
            if timeout {
                std::thread::sleep(std::time::Duration::from_millis(1300))
            } else {
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 1048577\r\n\r\n").unwrap()
            }
        });
        let s = Server {
            online: Some(
                Connection::with_limits(&url, String::new(), String::new(), 1, 1).unwrap(),
            ),
            ..Default::default()
        };
        let err = rt
            .block_on(s.call("get_configuration_info", json!({})))
            .unwrap_err();
        assert!(
            err.contains(if timeout {
                "таймаут"
            } else {
                "1 МиБ"
            }),
            "{err}"
        );
        peer.join().unwrap()
    }
}
#[test]
fn reference_is_complete() {
    let rows: Vec<Value> = serde_json::from_str(include_str!("../src/bsl.json")).unwrap();
    assert_eq!(rows.len(), 200);
    for row in rows {
        for k in ["Name", "NameEn", "Syntax", "Parameters", "Example"] {
            assert!(!row[k].as_str().unwrap().trim().is_empty(), "{row}")
        }
    }
}

#[test]
fn journal_opt_in_and_rotation() {
    use mcp_1c_rust::diagnostics::{Filter, Journal};
    let dir = Folder::new("rotation");
    let path = dir.0.join("server.log");
    let journal = Journal::new(path.clone());
    let server = Server {
        journal: journal.clone(),
        label: "Example".into(),
        ..Default::default()
    };
    let rt = Runtime::new().unwrap();
    let run = |args| rt.block_on(server.call("invalid", args)).unwrap_err();
    run(json!({"query":"private-value"}));
    assert!(!path.exists());
    journal.configure(true, false, false, false).unwrap();
    run(json!({"query":"private-value"}));
    let filter = Filter::default();
    let page = journal.page(&filter, 0).unwrap();
    assert_eq!(page["total"], 2);
    assert!(!page.to_string().contains("private-value"));
    assert!(page["rows"][0].get("request").is_none());
    journal.configure(true, true, false, false).unwrap();
    run(
        json!({"query":"normal","other":{"Authorization":"private-value","access_token":"private-value","Пароль":"private-value","api-key":"private-value"},"arr":["Bearer private-value","password=private-value","https://reader:private-value@host/"],"columns":["key"],"rows":[["private-value"]]}),
    );
    let page = journal.page(&filter, 0).unwrap();
    assert!(!page.to_string().contains("private-value"));
    assert_eq!(page["rows"][0]["request"]["query"], "normal");
    assert_eq!(page["rows"][0]["id"], page["rows"][1]["id"]);
    run(json!({"body":"a".repeat(68000)}));
    assert!(journal.page(&filter, 0).unwrap()["rows"][0]["request"]["omitted"].is_string());
    for i in 0..150 {
        run(json!({"body":"a".repeat(63000),"number":i}));
    }
    for i in 1..=3 {
        assert!(
            dir.0
                .join(format!("server.log.{i}"))
                .metadata()
                .unwrap()
                .len()
                <= 2097152
        );
    }
    assert!(!dir.0.join("server.log.4").exists());
    let f = Filter {
        level: "ERROR".into(),
        search: "INVALID".into(),
        ..Filter::default()
    };
    let page = journal.page(&f, 25).unwrap();
    assert_eq!(page["rows"].as_array().unwrap().len(), 25);
    let file = dir.0.join("export.json");
    let count = journal.export(&f, &file).unwrap();
    assert_eq!(page["total"], count);
    assert!(count < 150);
    assert!(journal.export(&f, &file).is_err());
    let data: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(data[0]["request"]["number"], 149);
    assert!(
        data.as_array()
            .unwrap()
            .iter()
            .all(|row| row["level"] == "ERROR")
    );
    journal.configure(false, false, false, false).unwrap();
    journal.clear().unwrap();
    run(json!({}));
    assert_eq!(journal.page(&filter, 0).unwrap()["total"], 0);
    dir.put("server.log", "other");
    assert!(journal.configure(true, false, false, false).is_err());
    assert!(journal.clear().is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "other");
}

#[test]
fn cli_diagnostics_keep_stdout_clean() {
    let dir = Folder::new("stdio-diag");
    let file = dir.0.join("server.log");
    for flags in [
        vec![],
        vec!["--verbose"],
        vec!["--debug", "--debug-json", "--verbose", "--quiet"],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-1c-rust"))
            .args(["--stdio", "--no-mcp-env", "--log-file"])
            .arg(&file)
            .args(&flags)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(),"{}",json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bsl_syntax_help","arguments":{"query":"strlen"}}})).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let res: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(res["result"]["isError"], false);
        assert_eq!(!out.stderr.is_empty(), flags.len() == 1);
        assert_eq!(file.exists(), flags.contains(&"--debug"));
    }
    let output = dir.0.join("export.json");
    let status = Command::new(env!("CARGO_BIN_EXE_mcp-1c-rust"))
        .arg("--log-file")
        .arg(file)
        .arg("--export-log")
        .arg(&output)
        .args(["--log-tool", "bsl_syntax_help", "--log-level", "INFO"])
        .status()
        .unwrap();
    assert!(status.success());
    let exported: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(exported.as_array().unwrap().len(), 1);
    assert_eq!(exported[0]["response"][0]["NameEn"], "StrLen");
}

// Проверяем публичный маршрут MCP на минимальной вымышленной выгрузке с пространствами имён.
fn indexed_sample() -> (Folder, Server) {
    let f = Folder::new("index");
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Демо</Name></Properties></Configuration></MetaDataObject>");
    f.put("Catalogs/Товар.xml",r#"<MetaDataObject xmlns="urn:demo"><Catalog uuid="aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"><Properties><Name>Товар</Name><Comment>Учебная карточка</Comment></Properties></Catalog></MetaDataObject>"#);
    f.put("Documents/Заказ.xml",r#"<MetaDataObject xmlns="urn:demo" xmlns:v="urn:types"><Document><Properties><Name>Заказ</Name><RegisterRecords><Item>AccumulationRegister.Запасы</Item></RegisterRecords></Properties><ChildObjects><TabularSection><Properties><Name>Строки</Name></Properties><ChildObjects><Attribute><Properties><Name>Позиция</Name><Type><v:Type>cfg:CatalogRef.Товар</v:Type></Type></Properties></Attribute></ChildObjects></TabularSection></ChildObjects></Document></MetaDataObject>"#);
    f.put("Extensions/ДемоПлюс/Documents/Заказ.xml","<MetaDataObject><Document><Properties><Name>Заказ</Name></Properties></Document></MetaDataObject>");
    f.put(
        "Extensions/ДемоПлюс/Documents/Заказ/Ext/ObjectModule.bsl",
        "// Первая\n// Вторая\n// Третья",
    );
    f.put("Reports/Сводка.xml","<MetaDataObject><Report><Properties><Name>Сводка</Name></Properties></Report></MetaDataObject>");
    f.put("Reports/Сводка/Templates/СКД/Ext/Template.xml",r#"<DataCompositionSchema xmlns="urn:skd"><dataSet><name>Продажи</name><field><dataPath>Сумма</dataPath><field>Итого</field></field><query>ВЫБРАТЬ 1</query></dataSet><parameter><name>Дата</name></parameter></DataCompositionSchema>"#);
    f.put("Roles/Чтение/Ext/Rights.xml",r#"<Rights xmlns="urn:rights"><object><name>Document.Заказ</name><right><name>Read</name><value>true</value><restrictionByCondition><condition>Где Код &lt; 10</condition></restrictionByCondition></right><right><name>Update</name><value>false</value></right></object><restrictionTemplate><name>Отбор</name><condition>Тест</condition></restrictionTemplate></Rights>"#);
    let server = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    (f, server)
}
#[test]
fn index_navigation_and_extensions() {
    let (_f, server) = indexed_sample();
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(server.call(name, a));
    let found = call(
        "find_object",
        json!({"query":"{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}"}),
    )
    .unwrap();
    assert_eq!(found["rows"][0]["object"], "Catalog.Товар");
    let item = call("object_dossier", json!({"query":"документ.заказ"})).unwrap();
    assert_eq!(item["movements"][0], "AccumulationRegister.Запасы");
    assert_eq!(item["extensions"][0], "ДемоПлюс");
    assert_eq!(item["modules"], json!([]));
    assert_eq!(
        call("object_dossier", json!({"query":"Товар"})).unwrap()["incoming"][0],
        "Document.Заказ"
    );
    let ext = call(
        "find_object",
        json!({"query":"Заказ","extension":"ДемоПлюс"}),
    )
    .unwrap();
    let path = &ext["rows"][0]["modules"][0];
    assert!(call("read_module", json!({"path":path})).is_err());
    assert!(call("read_module", json!({"path":"../bad.bsl"})).is_err());
    assert_eq!(
        call(
            "read_module",
            json!({"path":path,"extension":"ДемоПлюс","offset":1,"limit":1})
        )
        .unwrap()["text"],
        "// Вторая"
    );
}
#[test]
fn index_rights_and_report() {
    let (_f, server) = indexed_sample();
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(server.call(name, a)).unwrap();
    let rights = call(
        "role_rights",
        json!({"role":"чтение","query":"Документ.Заказ"}),
    );
    assert_eq!(rights["total"], 2);
    assert_eq!(rights["has_explicit_entries"], true);
    let absent = call(
        "role_rights",
        json!({"role":"чтение","query":"Документ.Другой"}),
    );
    assert_eq!(absent["has_explicit_entries"], false);
    assert_eq!(absent["effective_access"], "not_evaluated");
    assert_eq!(absent["defaults_by_role"], rights["defaults_by_role"]);
    assert_eq!(rights["rows"][0]["rls"][0]["condition"], "Где Код < 10");
    assert_eq!(rights["rows"][1]["value"], "false");
    assert_eq!(
        call("role_rights", json!({"offset":2,"limit":1}))["rows"][0]["template"],
        "Отбор"
    );
    let report = call("object_dossier", json!({"query":"Отчёт.Сводка"}));
    assert_eq!(
        report["schemas"][0]["datasets"][0]["fields"][0]["path"],
        "Сумма"
    );
    assert_eq!(report["schemas"][0]["settings"][0]["name"], "Дата");
}
#[test]
fn index_refresh_and_docs() {
    let (f, server) = indexed_sample();
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(server.call(name, a));
    let md = call("object_markdown", json!({"query":"Заказ"})).unwrap();
    assert!(
        md["markdown"]
            .as_str()
            .unwrap()
            .contains("Строки | Позиция")
    );
    let out = f.0.join("docs");
    let dump = server.dump.as_ref().unwrap();
    assert_eq!(dump.export_docs(&out).unwrap(), 5);
    assert!(dump.export_docs(&out).is_err());
    assert!(
        fs::read_to_string(out.join("README.md"))
            .unwrap()
            .contains("Catalog.Товар")
    );
    f.put("Catalogs/Товар.xml", "<broken");
    call("reload_dump", json!({})).unwrap();
    assert!(call("find_object", json!({"query":"Товар"})).is_err());
    let status = call("index_status", json!({})).unwrap();
    assert_eq!(status["errors"]["total"], 1);
    assert_eq!(status["reused"], status["parsed_files"]);
}

#[test]
fn mixed_index_keeps_local_scope() {
    let (f, mut server) = indexed_sample();
    server.online =
        Some(Connection::new("http://localhost:1", String::new(), String::new()).unwrap());
    f.put("Catalogs/Заказ.xml","<MetaDataObject><Catalog><Properties><Name>Заказ</Name></Properties></Catalog></MetaDataObject>");
    f.put("Documents/Заказ/Ext/ObjectModule.bsl", "// Основной");
    let path = "Extensions/ДемоПлюс/Documents/Заказ/Ext/ObjectModule.bsl";
    f.put(path, "&Перед(\"Проверка\")");
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(server.call(name, a));
    assert_eq!(
        call("find_object", json!({"query":"Заказ"})).unwrap()["total"],
        2
    );
    assert!(call("object_dossier", json!({"query":"Заказ"})).is_err());
    let fields = call(
        "object_dossier",
        json!({"query":"Document.Заказ","section":"fields","limit":1}),
    )
    .unwrap();
    assert_eq!(fields["total"], 2);
    let code = call("read_module", json!({"path":path,"extension":"ДемоПлюс"})).unwrap();
    assert_eq!(code["hooks"][0]["method"], "Проверка");
    assert_eq!(code["base_path"], "Documents/Заказ/Ext/ObjectModule.bsl");
}

// Сценарии 0.7–0.10 не требуют платформы и не используют рабочие конфигурации.
#[test]
fn graph_calls_and_hooks() {
    let (f, server) = indexed_sample();
    f.put(
        "CommonModules/Service/Ext/Module.bsl",
        "Procedure Compute()\n Compute(); // Ignored()\n Message(\"Other()\");\nEndProcedure",
    );
    f.put(
        "Documents/Заказ/Ext/ObjectModule.bsl",
        "Procedure Run()\n Service.Compute();\nEndProcedure",
    );
    f.put(
        "Extensions/ДемоПлюс/CommonModules/Service/Ext/Module.bsl",
        "&Перед(\"Compute\")\nПроцедура До()\nКонецПроцедуры",
    );
    let rt = Runtime::new().unwrap();
    let v = rt
        .block_on(server.call("method_calls", json!({"query":"Service.Compute"})))
        .unwrap();
    assert_eq!(v["total"], 1);
    let row = &v["rows"][0];
    assert_eq!(row["incoming"].as_array().unwrap().len(), 2);
    assert_eq!(row["outgoing"].as_array().unwrap().len(), 2);
    assert_eq!(row["hooks"][0]["method"], "до");
    assert_eq!(row["outgoing"][0]["recursive"], true);
}
#[test]
fn check_platform_calls() {
    let rt = Runtime::new().unwrap();
    let v=rt.block_on(Server::default().call("check_bsl",json!({"code":"Т = Новый ТаблицаЗначений(); Т.НеверныйМетод(); СтрНайти(1); // Нет()\n"}))).unwrap();
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["kind"] == "arity")
    );
    assert_eq!(v["diagnostics"][0]["name"], "таблицазначений.неверныйметод");
}
#[test]
fn offline_aliases_and_temp() {
    let (f, server) = indexed_sample();
    f.put("AccumulationRegisters/Ост.xml","<MetaDataObject><AccumulationRegister><Properties><Name>Ост</Name></Properties><ChildObjects><Resource><Properties><Name>Сумма</Name></Properties></Resource></ChildObjects></AccumulationRegister></MetaDataObject>");
    let rt = Runtime::new().unwrap();
    let validate = |q: &str| {
        rt.block_on(server.call("validate_query_offline", json!({"query":q})))
            .unwrap()
    };
    let v = validate(
        "ВЫБРАТЬ Т.Код КАК Артикул ПОМЕСТИТЬ ВТ ИЗ Справочник.Товар КАК Т; ВЫБРАТЬ В.Артикул, В.Ошибка ИЗ ВТ КАК В",
    );
    assert_eq!(v["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(v["diagnostics"][0]["unknown_field"], "ошибка");
    // Повтор псевдонима во вложенной выборке не связывает два разных источника.
    let nested = validate(
        "ВЫБРАТЬ Т.Артикул ИЗ (ВЫБРАТЬ Т.Код КАК Артикул ИЗ Справочник.Товар КАК Т) КАК Т ГДЕ Т.Артикул = &Код",
    );
    assert_eq!(nested["diagnostics"], json!([]));
    let bad = validate("ВЫБРАТЬ Т.Код ИЗ Справочник.Товар КАК Т ГДЕ Неизвестно = 1");
    assert_eq!(bad["diagnostics"][0]["unknown_field"], "неизвестно");
    assert_eq!(
        validate("ВЫБРАТЬ О.СуммаОстаток ИЗ РегистрНакопления.Ост.Остатки(&Д, ) КАК О")["diagnostics"],
        json!([])
    );
    assert_eq!(
        validate("ВЫБРАТЬ Дата ИЗ Справочник.Товар")["diagnostics"][0]["unknown_field"],
        "дата"
    );
    assert!(
        validate("SELECT T.Code FROM Catalog.Missing AS T")["diagnostics"][0]["unknown_table"]
            .is_string()
    );
}
#[test]
fn package_http_and_legacy() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let thread = std::thread::spawn(move || {
        for status in ["200 OK", "404 Not Found"] {
            let (mut stream, _) = socket.accept().unwrap();
            let mut input = BufReader::new(&stream);
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            assert!(line.starts_with("POST /query-package "));
            let mut len = 0;
            loop {
                line.clear();
                assert!(input.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(size) = line.to_lowercase().strip_prefix("content-length:") {
                    len = size.trim().parse().unwrap()
                }
            }
            let mut buf = vec![0; len];
            input.read_exact(&mut buf).unwrap();
            let body: Value = serde_json::from_slice(&buf).unwrap();
            assert_eq!(body["tables"], json!([1, 2]));
            assert_eq!(body["result_indices"], json!([1, 0]));
            assert_eq!(body["parameters"]["D"]["type"], "date");
            let data = r#"{"results":[{"index":1,"rows":[[5]]},{"index":0,"rows":[[4]]}]}"#;
            write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",
                data.len()
            )
            .unwrap();
        }
    });
    let server = Server {
        online: Some(Connection::new(&url, String::new(), String::new()).unwrap()),
        ..Default::default()
    };
    let rt = Runtime::new().unwrap();
    let call = |a| rt.block_on(server.call("query_package", a));
    let data = json!({"protocol":"legacy","query":"SELECT 4 AS X INTO Temp; SELECT X FROM Temp; SELECT 5","parameters":{"D":{"type":"date","value":"2024-02-29"}},"result_indices":[1,0]});
    assert_eq!(call(data.clone()).unwrap()["results"][0]["rows"][0][0], 5);
    assert!(call(data).unwrap_err().contains("query-package"));
    thread.join().unwrap();
    for a in [
        json!({"query":"SELECT 1; DELETE T"}),
        json!({"query":"SELECT 1","result_indices":[0,0]}),
        json!({"query":"SELECT 1","parameters":{"A":{"type":"date","value":"2023-02-29"}}}),
    ] {
        assert!(!call(a).unwrap_err().contains("недоступен"))
    }
}
#[test]
fn memory_scopes_and_persistence() {
    let f = Folder::new("memory");
    let rt = Runtime::new().unwrap();
    let call = |id: &str, write: bool, name: &str, a| {
        rt.block_on(
            Server {
                memory: Some(mcp_1c_rust::memory::Store::open(&f.0, id, write).unwrap()),
                ..Default::default()
            }
            .call(name, a),
        )
    };
    let id = call(
        "a",
        true,
        "memory_add",
        json!({"scope":"notes","title":"Тест","text":"Описание","tags":["Метка"]}),
    )
    .unwrap()["id"]
        .clone();
    assert_eq!(
        call("b", false, "memory_search", json!({"scope":"notes"})).unwrap()["total"],
        0
    );
    assert_eq!(
        call(
            "a",
            false,
            "memory_search",
            json!({"scope":"notes","query":"метка тест"})
        )
        .unwrap()["total"],
        1
    );
    call(
        "a",
        true,
        "memory_add",
        json!({"scope":"templates","kind":"query","title":"Пример","text":"SELECT 1"}),
    )
    .unwrap();
    assert_eq!(
        call("b", false, "memory_search", json!({"scope":"templates"})).unwrap()["total"],
        1
    );
    let args = json!({"scope":"notes","id":id});
    assert!(call("a", false, "memory_remove", args.clone()).is_err());
    assert!(call("b", true, "memory_remove", args.clone()).is_err());
    call("a", true, "memory_remove", args).unwrap();
    assert_eq!(
        call("a", false, "memory_search", json!({"scope":"notes"})).unwrap()["total"],
        0
    );
}
#[cfg(feature = "project")]
#[test]
fn external_copy_on_edit() {
    let f = Folder::new("external");
    let rt = Runtime::new().unwrap();
    f.put("schema.xml", "<DataCompositionSchema/>");
    let server = Server {
        project: Some(mcp_1c_rust::project::Project::open(&f.0).unwrap()),
        ..Default::default()
    };
    let call = |name: &str, a| rt.block_on(server.call(name, a));
    call(
        "external_init",
        json!({"kind":"epf","output":"first","name":"Demo"}),
    )
    .unwrap();
    call(
        "external_init",
        json!({"kind":"erf","output":"second","name":"Report","schema_path":"schema.xml"}),
    )
    .unwrap();
    let src = json!({"directory":"first","path":"Demo/Ext/ObjectModule.bsl"});
    let hash = call("external_read", src.clone()).unwrap()["sha256"].clone();
    let mut args = src.clone();
    args["expected_sha256"] = json!("bad");
    args["content"] = json!("// test");
    args["output"] = json!("new");
    assert!(call("external_edit", args.clone()).is_err());
    args["expected_sha256"] = hash.clone();
    call("external_edit", args.clone()).unwrap();
    assert!(call("external_edit", args).is_err());
    assert_eq!(call("external_read", src).unwrap()["sha256"], hash);
    assert_eq!(
        fs::read_to_string(f.0.join("new/Demo/Ext/ObjectModule.bsl")).unwrap(),
        "// test"
    );
    assert!(
        call(
            "external_read",
            json!({"directory":"second","path":"../schema.xml"})
        )
        .is_err()
    );
}

/// Каждый вызов поднимает новый процесс. Так тест обнаружит зависимость от кэша
/// и потерю привязки заметок после изменения отображаемого имени базы.
#[test]
fn stdio_memory_restart_and_rename() {
    let dir = Folder::new("restart");
    let run = |name: &str, key: &str, write: bool, tool: &str, mut args: Value| {
        dir.put(
            "bases.json",
            &json!([{"name":name,"memory_id":key,"base":"http://127.0.0.1:1"}]).to_string(),
        );
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mcp-1c-rust"));
        cmd.args(["--no-mcp-env", "--stdio", "--bases"])
            .arg(dir.0.join("bases.json"))
            .arg("--memory-dir")
            .arg(&dir.0);
        if write {
            cmd.arg("--memory-write");
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        args["base"] = json!(name);
        writeln!(child.stdin.take().unwrap(),"{}",json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}})).unwrap();
        let data = child.wait_with_output().unwrap();
        assert!(data.status.success());
        let v: Value = serde_json::from_slice(&data.stdout).unwrap();
        if v["result"]["isError"] == true || v.get("error").is_some() {
            return Value::Null;
        }
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    };
    let note = json!({"scope":"notes","title":"Тест","text":"Описание"});
    let id = run("А", "a", true, "memory_add", note.clone())["id"].clone();
    assert!(id.is_string());
    assert!(
        run(
            "А",
            "a",
            true,
            "memory_add",
            json!({"scope":"templates","kind":"query","title":"Тест","text":"SELECT 1"})
        )["id"]
            .is_string()
    );
    assert!(run("Б", "a", false, "memory_add", note).is_null());
    for (key, scope, total) in [("a", "notes", 1), ("b", "notes", 0), ("b", "templates", 1)] {
        assert_eq!(
            run("Б", key, false, "memory_search", json!({"scope":scope}))["total"],
            total
        );
    }
    run(
        "Б",
        "a",
        true,
        "memory_remove",
        json!({"scope":"notes","id":id}),
    );
    assert_eq!(
        run("Б", "a", false, "memory_search", json!({"scope":"notes"}))["total"],
        0
    );
}

/// Версия определяется до POST. После истечения срока ожидания второй запрос
/// недопустим, поскольку платформа могла уже создать временные таблицы.
#[test]
fn native_package_timeout_no_retry() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        for prefix in ["GET /version ", "POST /query-package "] {
            let (mut stream, _) = socket.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0);
            }
            assert!(headers.starts_with(prefix));
            if prefix.starts_with("GET") {
                let body = r#"{"version":"0.11.0"}"#;
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            } else {
                assert!(
                    headers
                        .to_lowercase()
                        .contains("application/json; charset=utf-8")
                );
                std::thread::sleep(std::time::Duration::from_millis(1300));
            }
        }
        socket.set_nonblocking(true).unwrap();
        assert_eq!(
            socket.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    });
    let server = Server {
        online: Some(Connection::new(&url, String::new(), String::new()).unwrap()),
        ..Default::default()
    };
    let e = Runtime::new()
        .unwrap()
        .block_on(server.call("query_package", json!({"query":"SELECT 1","timeout":1})))
        .unwrap_err();
    assert!(e.contains("таймаут"), "{e}");
    peer.join().unwrap();
}

// Проверяем закрытый режим и на уровне списка команд, и при прямом вызове.
// Смена имени базы не должна переносить права другой записи.
#[test]
fn record_access_is_per_connection() {
    let rt = Runtime::new().unwrap();
    let config = json!([{"name":"old","base":"http://127.0.0.1:1"},{"name":"writer","base":"http://127.0.0.1:1","access":"full"}]);
    let server = Server::from_bases(&config, |_| None).unwrap();
    let tools = server.tools();
    for op in ["create_record", "update_record", "delete_record"] {
        let t = tools.iter().find(|t| t["name"] == op).unwrap();
        assert_eq!(
            t["inputSchema"]["properties"]["base"]["enum"],
            json!(["writer"])
        );
        assert!(
            rt.block_on(server.call(op, json!({"base":"old","confirm":true})))
                .unwrap_err()
                .contains("недоступен")
        );
    }
    assert!(
        Server::from_bases(
            &json!([{"name":"a","base":"http://127.0.0.1","access":"yes"}]),
            |_| None
        )
        .is_err()
    );
    // Старый запрос должен завершаться до обращения к HTTP, даже для full.
    let delete = tools.iter().find(|t| t["name"] == "delete_record").unwrap();
    assert!(
        delete["inputSchema"]["properties"]
            .get("permanent")
            .is_none()
    );
    for key in ["permanent", "Permanent"] {
        let args = json!({"base":"writer","object_type":"Catalog","object_name":"Demo","uuid":"c84cce47-3dc1-4572-9dc8-152e157b2902","expected_version":"v1","confirm":true,(key):true});
        assert!(
            rt.block_on(server.call("delete_record", args))
                .unwrap_err()
                .contains("Неизвестный параметр")
        );
    }
    let mut args = json!({"base":"writer","object_type":"Catalog","object_name":"Demo","values":{"Наименование":"Тест"},"confirm":false});
    let bad = rt
        .block_on(server.call("create_record", args.clone()))
        .unwrap_err();
    assert!(bad.contains("confirm"));
    args["confirm"] = json!(true);
    args["object_name"] = json!("Demo.Ссылка");
    assert!(
        rt.block_on(server.call("create_record", args))
            .unwrap_err()
            .contains("техническое")
    );
}

#[test]
fn record_write_checks_service_before_post() {
    for (authorized, op, marked, deleted) in [
        (false, "create_record", false, false),
        (true, "create_record", false, false),
        (true, "delete_record", true, false),
        (true, "delete_record", false, false),
        (true, "delete_record", true, true),
    ] {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", socket.local_addr().unwrap());
        let peer = std::thread::spawn(move || {
            for route in ["GET /version ", "POST /record-write "] {
                let (mut stream, _) = socket.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut headers).unwrap() > 0)
                }
                assert!(headers.starts_with(route));
                let body=if route.starts_with("GET"){
                    json!({"version":"1.0.0","record_protocol":"mcp-1c-rust/records-1","can_write":authorized})
                }else{
                    assert!(headers.to_lowercase().contains("x-mcp-access: full"));
                    let len=headers.to_lowercase().lines().find_map(|s|s.strip_prefix("content-length: ")).unwrap().parse().unwrap();
                    let mut buf=vec![0;len];
                    reader.read_exact(&mut buf).unwrap();
                    let data:Value=serde_json::from_slice(&buf).unwrap();
                    assert_eq!(data["operation"],op);
                    assert!(data.get("permanent").is_none());
                    assert_eq!(data["confirm"],true);
                    json!({"operation":op,"marked":marked,"deleted":deleted,"uuid":"ca37da3d-a5a2-42f3-afe6-a78573adecb0","committed":true,"version":"1"})
                }.to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                if !authorized {
                    break;
                }
            }
        });
        let s = Server {
            online: Some(
                Connection::new(&url, String::new(), String::new())
                    .unwrap()
                    .with_access("full")
                    .unwrap(),
            ),
            ..Default::default()
        };
        let args = if op == "delete_record" {
            json!({"object_type":"Catalog","object_name":"Demo","uuid":"ca37da3d-a5a2-42f3-afe6-a78573adecb0","expected_version":"v1","confirm":true})
        } else {
            json!({"object_type":"Справочник","object_name":"Demo","values":{"Наименование":"Тест"},"confirm":true})
        };
        let result = Runtime::new().unwrap().block_on(s.call(op, args));
        if op == "delete_record" && (!marked || deleted) {
            assert!(result.unwrap_err().contains("не подтверждена"));
        } else if authorized {
            assert_eq!(result.unwrap()["committed"], true)
        } else {
            assert!(result.unwrap_err().contains("MCP_Запись"))
        }
        peer.join().unwrap()
    }
}

const MODULE: &str = "CommonModules/Demo/Ext/Module.bsl";
fn demo_v2(f: &Folder) -> Server {
    f.put("Configuration.xml","<MetaDataObject><Configuration><Properties><Name>Test</Name></Properties></Configuration></MetaDataObject>");
    f.put("Catalogs/A.xml","<MetaDataObject><Catalog><Properties><Name>A</Name><Type>cfg:CatalogRef.B</Type></Properties></Catalog></MetaDataObject>");
    f.put("Catalogs/B.xml","<MetaDataObject><Catalog><Properties><Name>B</Name></Properties></Catalog></MetaDataObject>");
    f.put(
        MODULE,
        r#"Процедура Старт()
    Шаг();
КонецПроцедуры
Процедура Шаг()
    З = Новый Запрос;
    З.Текст = "ВЫБРАТЬ Т.Код
    |ИЗ Справочник.Тест КАК Т ГДЕ Т.Код = &Код";
    Пока Истина Цикл
        З.Выполнить();
        // Ложный();
        Service.EndRun();
    КонецЦикла;
КонецПроцедуры"#,
    );
    f.put(
        "CommonModules/Service/Ext/Module.bsl",
        "Procedure EndRun() Export\nEndProcedure",
    );
    Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    }
}
#[test]
fn persistent_v2() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("disk");
    let d = Folder::new("cache");
    let _ = demo_v2(&f);
    let open = || Server {
        dump: Some(Dump::open(&f.0).unwrap().with_index(&d.0)),
        ..Default::default()
    };
    let search = |s: &Server| {
        rt.block_on(s.call("search_code", json!({"query":"Выполнить","mode":"fts"})))
            .unwrap()
    };
    let s = open();
    assert_eq!(search(&s)["rows"][0]["path"], MODULE);
    drop(s);
    let s = open();
    let status = rt.block_on(s.call("index_status", json!({}))).unwrap();
    assert!(status["sqlite_bytes"].as_i64().unwrap() > 0);
    assert_eq!(status["reused_modules"], 2);
    let first = rt
        .block_on(s.call(
            "search_code",
            json!({"mode":"fts","query":"Procedure","limit":1}),
        ))
        .unwrap();
    assert_eq!(first["has_more"], false);
    assert_eq!(
        rt.block_on(s.call("go_to_definition", json!({"query":"endrun"})))
            .unwrap()["rows"][0]["method"],
        "EndRun"
    );
    assert_eq!(status["reused"], 3);
    f.put(MODULE, "Procedure Changed()\nEndProcedure");
    rt.block_on(s.call("reload_dump", json!({}))).unwrap();
    assert_eq!(search(&s)["rows"], json!([]));
    assert_eq!(
        rt.block_on(s.call("index_status", json!({}))).unwrap()["reused_modules"],
        1
    );
    fs::remove_file(f.0.join(MODULE)).unwrap();
    rt.block_on(s.call("reload_dump", json!({}))).unwrap();
    assert_eq!(
        rt.block_on(s.call("search_code", json!({"mode":"fts","query":"Changed"})))
            .unwrap()["rows"],
        json!([])
    );
}
#[test]
fn paths_v2() {
    let f = Folder::new("paths");
    let s = demo_v2(&f);
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    let path = call(
        "find_call_path",
        json!({"from":"Demo.Старт","to":"Service.EndRun"}),
    );
    assert_eq!(path["path"][2]["caller_line"], 11);
    assert_eq!(
        call(
            "find_data_path",
            json!({"from":"Catalog.A","to":"Catalog.B"})
        )["path"],
        json!(["Catalog.A", "Catalog.B"])
    );
    assert_eq!(
        call("impact_analysis", json!({"query":"Catalog.B"}))["object"]["incoming"][0],
        "Catalog.A"
    );
    assert_eq!(
        call("find_calls_in_loop", json!({"path":MODULE}))["total"],
        2
    );
    assert_eq!(
        call("code_metrics", json!({"path":MODULE}))["rows"][1]["max_depth"],
        1
    );
    assert_eq!(
        call("infer_type", json!({"path":MODULE,"query":"З","line":9}))["rows"][0]["type"],
        "Запрос"
    );
    let q = call(
        "extract_queries",
        json!({"table":"Справочник.Тест","field":"код"}),
    );
    assert_eq!(q["rows"][0]["dependencies"]["parameters"][0], "код");
    assert_eq!(call("find_usages", json!({"query":"Ложный"}))["total"], 0);
    assert_eq!(
        call("go_to_definition", json!({"query":"шаг"}))["rows"][0]["line"],
        4
    );
    assert_eq!(
        call(
            "rename_preview",
            json!({"path":MODULE,"query":"Шаг","replacement":"Шаг2"})
        )["total"],
        2
    );
    assert!(
        rt.block_on(s.call("code_metrics", json!({"path":"../test.bsl"})))
            .is_err()
    );
}
#[test]
fn sessions_v2() {
    let f = Folder::new("session");
    let s = demo_v2(&f);
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a));
    let id = call("analysis_start", json!({})).unwrap()["session"].clone();
    for n in [
        "analysis_batch",
        "delete_record",
        "execute_query",
        "reload_dump",
        "analysis_end",
    ] {
        assert!(call("analysis_batch", json!({"session":id,"steps":[{"name":n}]})).is_err())
    }
    assert_eq!(
        call(
            "analysis_batch",
            json!({"session":id,"steps":[{"name":"extract_queries"},{"name":"index_status"}]})
        )
        .unwrap()["total"],
        2
    );
    assert_eq!(
        call(
            "analysis_result",
            json!({"session":id,"detail":"brief","limit":1})
        )
        .unwrap()["rows"][0]["result"]["total"],
        1
    );
    assert_eq!(
        call("analysis_end", json!({"session":id})).unwrap()["removed"],
        true
    );
    assert!(call("analysis_result", json!({"session":id})).is_err());
}
#[test]
fn edt_v2() {
    let f = Folder::new("edt");
    f.put(
        "src/Configuration/Configuration.mdo",
        r#"<Configuration uuid="1"><name>Demo</name></Configuration>"#,
    );
    f.put("src/Catalogs/Example/Example.mdo",r#"<Catalog uuid="2"><name>Example</name><attributes><name>Test</name></attributes></Catalog>"#);
    f.put(
        "src/Catalogs/Example/ObjectModule.bsl",
        "Procedure Hello()\nEndProcedure",
    );
    let s = Server {
        dump: Some(Dump::open(&f.0).unwrap()),
        ..Default::default()
    };
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    assert_eq!(call("get_configuration_info", json!({}))["name"], "Demo");
    assert_eq!(
        call(
            "get_object_structure",
            json!({"object_type":"Catalog","object_name":"Example"})
        )["name"],
        "Example"
    );
    let obj = call("object_dossier", json!({"query":"Catalog.Example"}));
    assert_eq!(obj["fields"][0]["name"], "Test");
    assert_eq!(obj["modules"][0], "Catalogs/Example/ObjectModule.bsl");
}
#[test]
fn compare_and_log_v2() {
    let f = Folder::new("one");
    let g = Folder::new("two");
    let mut s = Server::default();
    s.bases.insert("one".into(), demo_v2(&f));
    s.bases.insert("two".into(), demo_v2(&g));
    g.put(MODULE, "//changed");
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    let upgrade = call(
        "compare_configurations",
        json!({"base":"one","other":"two","query":"Catalog.B"}),
    );
    for key in ["base", "other"] {
        assert_eq!(upgrade["impact"][key]["object"]["incoming"][0], "Catalog.A");
    }
    assert_eq!(
        call(
            "compare_configurations",
            json!({"base":"one","other":"two"})
        )["rows"][0]["key"],
        MODULE
    );
    assert_eq!(
        call(
            "analyze_log",
            json!({"base":"two","content":"00:01.123456-123,TLOCK,1,abc\n00:02.123456-111,TLOCK,1,xyz"})
        )["rows"][0]["duration_total"],
        234
    );
}

#[test]
fn refresh_and_flow_v2() {
    let f = Folder::new("refresh");
    let s = demo_v2(&f);
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    assert_eq!(call("index_status", json!({}))["modules"], 2);
    f.put(
        "CommonModules/Added/Ext/Module.bsl",
        "Procedure A()\nTry\nExcept\nEndTry;\nReturn;\nX=2;\nEndProcedure",
    );
    call("index_refresh", json!({"mode":"start"}));
    for _ in 0..200 {
        if call("index_refresh", json!({"mode":"status"}))["state"] != "running" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10))
    }
    assert_eq!(
        call("index_refresh", json!({"mode":"status"}))["state"],
        "done"
    );
    assert_eq!(call("index_status", json!({}))["modules"], 3);
    let result = call(
        "analyze_flow",
        json!({"path":"CommonModules/Added/Ext/Module.bsl","query":"A"}),
    );
    assert_eq!(result["rows"][0]["kind"], "empty_except");
    assert_eq!(result["rows"][2]["kind"], "possibly_unreachable");
}
#[test]
fn git_v2() {
    let f = Folder::new("git");
    let s = demo_v2(&f);
    let git = |args: &[&str]| {
        let r = Command::new("git")
            .current_dir(&f.0)
            .args([
                "-c",
                "user.name=Tester",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.hooksPath=disabled",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    };
    git(&["init"]);
    git(&["add", MODULE]);
    git(&["commit", "-m", "Demo"]);
    let rt = Runtime::new().unwrap();
    let call = |name: &str| {
        rt.block_on(s.call(name, json!({"path":MODULE,"limit":1})))
            .unwrap()
    };
    assert!(
        call("git_history")["lines"][0]
            .as_str()
            .unwrap()
            .contains("Demo")
    );
    assert!(
        call("git_blame")["lines"][0]
            .as_str()
            .unwrap()
            .contains("Tester")
    );
    assert_eq!(call("git_history")["has_more"], false);
    assert_eq!(call("git_blame")["next_offset"], 1);
    let tail = rt
        .block_on(s.call("git_blame", json!({"path":MODULE,"offset":1,"limit":1000})))
        .unwrap();
    assert_eq!(tail["has_more"], false);
    assert!(tail["next_offset"].is_null());
    assert_eq!(tail["offset"], 1);
    f.put(MODULE, "Procedure Changed()\nEndProcedure");
    git(&["add", MODULE]);
    git(&["commit", "-m", "Second"]);
    assert_eq!(call("git_history")["next_offset"], 1);
    let older = rt
        .block_on(s.call("git_history", json!({"path":MODULE,"offset":1,"limit":1})))
        .unwrap();
    assert!(older["lines"][0].as_str().unwrap().contains("Demo"));
    f.put(MODULE, "Procedure Third()\nEndProcedure");
    assert!(call("review_changes")["total"].as_u64().unwrap() > 0)
}
#[test]
fn configured_reports_v2() {
    let f = Folder::new("reports");
    let _ = demo_v2(&f);
    f.put("report.sarif",r#"{"runs":[{"results":[{"ruleId":"Example","level":"error","message":{"text":"bad"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"Test.bsl"},"region":{"startLine":8}}}]}]}]}"#);
    f.put("report.xml",r#"<testsuite><testcase name="Ok"/><testcase name="Fail"><failure message="bad"/></testcase></testsuite>"#);
    let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-1c-rust"))
        .args(["--stdio", "--no-mcp-env", "--dump"])
        .arg(&f.0)
        .arg("--sarif")
        .arg(f.0.join("report.sarif"))
        .arg("--junit")
        .arg(f.0.join("report.xml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(input,"{}",json!({"jsonrpc":"2.0","id":0,"method":"tools/call","params":{"name":"workflow_check","arguments":{"mode":"testing","details":true}}})).unwrap();
    for name in ["diagnostic_report", "test_report"] {
        writeln!(input,"{}",json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":{}}})).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let response: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    let report: Value =
        serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["reports"]["test_report"]["summary"]["failed"], 1);
    assert_eq!(
        report["reports"]["diagnostic_report"]["rows"][0]["rule"],
        "Example"
    );
    assert!(text.contains("Example") && text.contains("Fail"), "{text}");
}

#[test]
fn http_queries_v2() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        for n in [1, 1, 2] {
            let (mut stream, _) = socket.accept().unwrap();
            let mut input = BufReader::new(&stream);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert!(input.read_line(&mut head).unwrap() > 0)
            }
            assert!(head.starts_with("POST /query "));
            let size = head
                .to_lowercase()
                .lines()
                .find_map(|s| {
                    s.strip_prefix("content-length: ")
                        .map(|v| v.parse::<usize>().unwrap())
                })
                .unwrap();
            let mut bytes = vec![0; size];
            input.read_exact(&mut bytes).unwrap();
            let args: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(args["limit"], 100);
            assert_eq!(args["query"], format!("SELECT {n}"));
            let body = json!({"rows":[[n]]}).to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let s = Server {
        online: Some(Connection::new(&url, "".into(), "".into()).unwrap()),
        ..Default::default()
    };
    let rt = Runtime::new().unwrap();
    assert!(
        rt.block_on(s.call("benchmark_query", json!({"query":"SELECT 1; SELECT 2"})))
            .is_err()
    );
    let b = rt
        .block_on(s.call("benchmark_query", json!({"query":"SELECT 1"})))
        .unwrap();
    assert_eq!(b["row_count"], 1);
    let c = rt
        .block_on(s.call(
            "compare_query_results",
            json!({"query":"SELECT 1","other":"SELECT 2"}),
        ))
        .unwrap();
    assert_eq!(c["equal_rows"], false);
    assert_eq!(c["first_difference"], 0);
    peer.join().unwrap()
}
#[test]
fn forms_and_extensions_v2() {
    let f = Folder::new("forms");
    let s = demo_v2(&f);
    let path = "Catalogs/A/Forms/Main/Ext/Form.xml";
    f.put(
        path,
        r#"<Form><Events><Event name="OnOpen">Start</Event></Events></Form>"#,
    );
    f.put(
        "Catalogs/A/Forms/Main/Ext/Form/Module.bsl",
        "Procedure Start()\nEndProcedure",
    );
    f.put(
        "Extensions/Fix/CommonModules/Demo/Ext/Module.bsl",
        "Procedure Fix()\nEndProcedure",
    );
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    assert_eq!(
        call("get_form_handlers", json!({"path":path}))["events"][0]["definitions"][0]["line"],
        1
    );
    let result = call("compare_extensions", json!({"extension":"Fix"}));
    assert!(
        result["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == MODULE && r["change"] == "changed")
    );
    assert!(
        call(
            "compare_modules",
            json!({"path":MODULE,"other":"Catalogs/A/Forms/Main/Ext/Form/Module.bsl"})
        )["total"]
            .as_u64()
            .unwrap()
            > 0
    );
}

#[test]
fn guides_and_prompts() {
    let rt = Runtime::new().unwrap();
    let s = Server::default();
    let rpc = |method: &str, params: Value| {
        rt.block_on(mcp_1c_rust::rpc::handle(
            &s,
            json!({"jsonrpc":"2.0","id":9,"method":method,"params":params}),
        ))
        .unwrap()
    };
    let init = rpc("initialize", json!({}));
    assert!(init["result"]["capabilities"]["resources"].is_object());
    assert!(
        init["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("tools/list")
    );
    let list = rpc("resources/list", json!({}));
    let items = list["result"]["resources"].as_array().unwrap();
    assert_eq!(items.len(), 16);
    for item in items {
        let doc = rpc("resources/read", json!({"uri":item["uri"]}));
        let body = doc["result"]["contents"][0]["text"].as_str().unwrap();
        let prompt = rpc(
            "prompts/get",
            json!({"name":item["name"],"arguments":{"task":"Пример"}}),
        );
        let text = prompt["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap();
        assert!(text.contains(body.lines().last().unwrap()) && text.contains("Пример"));
    }
    assert_eq!(
        rpc("resources/read", json!({"uri":"file:///other"}))["error"]["code"],
        -32002
    );
    assert_eq!(rpc("resources/read", json!({}))["error"]["code"], -32602);
}

#[test]
fn xml_checks_and_patch() {
    let rt = Runtime::new().unwrap();
    let s = Server::default();
    let call = |name: &str, a| rt.block_on(s.call(name, a));
    for (kind, xml) in [
        (
            "form",
            r#"<Form><Attributes><Attribute name="A" id="1"/><Attribute name="a" id="2"/></Attributes></Form>"#,
        ),
        (
            "skd",
            "<DataCompositionSchema><dataSet><name>A</name><field/></dataSet></DataCompositionSchema>",
        ),
        (
            "role",
            "<Rights><object><name>A</name><right><name>Edit</name><value>bad</value></right></object></Rights>",
        ),
        ("meta", "<MetaDataObject><Catalog/></MetaDataObject>"),
        ("cfe", "<MetaDataObject><Configuration/></MetaDataObject>"),
    ] {
        let v = call("xml_validate", json!({"kind":kind,"content":xml})).unwrap();
        assert_eq!(v["valid"], false, "{kind}");
        assert_eq!(v["errors"][0]["line"], 1);
    }
    let mut args = json!({"kind":"skd","content":r#"<d:DataCompositionSchema xmlns:d="urn:x"><dataSet><name a=">"><![CDATA[Данные]]></name></dataSet></d:DataCompositionSchema>"#,"path":"DataCompositionSchema/dataSet/name","expected":"Данные","replacement":"А&<Б>"});
    let v = call("xml_patch", args.clone()).unwrap();
    assert_eq!(v["valid"], true);
    assert!(
        v["content"]
            .as_str()
            .unwrap()
            .contains(r#"<name a=">">А&amp;&lt;Б&gt;</name>"#)
    );
    args["content"] = v["content"].clone();
    assert!(call("xml_patch", args.clone()).is_err());
    args["content"] = json!(
        "<DataCompositionSchema><dataSet><name>Данные</name><name>Данные</name></dataSet></DataCompositionSchema>"
    );
    assert!(call("xml_patch", args).is_err());
    assert!(call("xml_validate", json!({"kind":"role","content":"<Rights>"})).is_err());
}

#[test]
fn offline_workflows() {
    let f = Folder::new("workflows");
    let s = demo_v2(&f);
    let rt = Runtime::new().unwrap();
    let call = |a| rt.block_on(s.call("workflow_check", a));
    let perf =
        call(json!({"mode":"performance","path":MODULE,"content":"00:01.123456-123,TLOCK,1,abc"}))
            .unwrap();
    assert_eq!(
        perf["reports"]["analyze_log"]["rows"][0]["duration_total"],
        123
    );
    assert!(perf["reports"]["extract_queries"]["rows"][0].is_object());
    assert!(call(json!({"mode":"debug","path":MODULE,"query":"Шаг"})).unwrap()["reports"]["analyze_flow"].is_object());
    assert_eq!(
        call(json!({"mode":"impact","query":"Catalog.B"})).unwrap()["reports"]["impact_analysis"]["object"]
            ["incoming"][0],
        "Catalog.A"
    );
    for args in [
        json!({"mode":"testing"}),
        json!({"mode":"debug"}),
        json!({"mode":"update_record"}),
    ] {
        assert!(call(args).is_err())
    }
}

#[test]
fn subscription_sources_and_cycles() {
    let f = Folder::new("subscriptions");
    let server = demo_v2(&f);
    for (name, src) in [
        ("All", "CatalogObject"),
        ("Direct", "CatalogObject.A"),
        ("Manager", "CatalogManager.A"),
        ("ManagerAll", "CatalogManager"),
        ("WrongManager", "DocumentManager"),
        ("OtherManager", "CatalogManager.B"),
        ("Nested", "DefinedType.Outer"),
        ("Wrong", "DocumentObject"),
        ("Other", "CatalogObject.B"),
    ] {
        f.put(&format!("EventSubscriptions/{name}.xml"),&format!("<MetaDataObject><EventSubscription><Properties><Name>{name}</Name><Source><TypeSet>cfg:{src}</TypeSet></Source><Event>BeforeWrite</Event><Handler>cfg:CatalogObject.A</Handler></Properties></EventSubscription></MetaDataObject>"));
    }
    for (name, src) in [("Inner", "CatalogObject.A"), ("Outer", "DefinedType.Inner")] {
        f.put(&format!("DefinedTypes/{name}.xml"),&format!("<MetaDataObject><DefinedType><Properties><Name>{name}</Name><Type><Type>cfg:{src}</Type><TypeSet>cfg:DefinedType.Outer</TypeSet></Type></Properties></DefinedType></MetaDataObject>"));
    }
    let rt = Runtime::new().unwrap();
    for a in [
        json!({"name":"A"}),
        json!({"name":"a","object_type":"Catalog"}),
    ] {
        let rows = rt
            .block_on(server.call("find_event_subscriptions", a))
            .unwrap();
        assert_eq!(
            rows.as_array()
                .unwrap()
                .iter()
                .map(|r| &r["name"])
                .collect::<Vec<_>>(),
            ["All", "Direct", "Manager", "ManagerAll", "Nested"]
        );
    }
}
#[test]
fn search_continuation_and_index_refresh() {
    let f = Folder::new("continuation");
    let server = demo_v2(&f);
    let rt = Runtime::new().unwrap();
    let call = |name: &str, a| rt.block_on(server.call(name, a)).unwrap();
    let data = (0..51)
        .map(|i| format!("Procedure Foo{i}()\n    marker = alpha;\nEndProcedure\n"))
        .collect::<String>();
    f.put(MODULE, &data);
    for mut args in [
        json!({"mode":"exact","query":"marker"}),
        json!({"mode":"regex","query":"marker"}),
        json!({"query":"marker"}),
        json!({"mode":"all_of","terms":["marker","alpha"]}),
    ] {
        let first = call("search_code", args.clone());
        assert_eq!(first["rows"].as_array().unwrap().len(), 50);
        assert_eq!(first["has_more"], true);
        assert_eq!(first["next_offset"], 50);
        args["offset"] = first["next_offset"].clone();
        let last = call("search_code", args.clone());
        assert_eq!(last["rows"][0]["line"], 152);
        assert_eq!(last["has_more"], false);
        assert!(last["next_offset"].is_null());
        args["offset"] = json!(1);
        assert_eq!(call("search_code", args)["has_more"], false);
    }
    let find = || call("go_to_definition", json!({"query":"foo1"}));
    assert_eq!(find()["rows"][0]["method"], "Foo1");
    f.put(MODULE, "Procedure Other()\nEndProcedure");
    assert_eq!(find()["total"], 1);
    call("reload_dump", json!({}));
    assert_eq!(find()["total"], 0);
}

#[test]
fn report_index_distinguishes_spreadsheet_and_schema() {
    let f = Folder::new("sheet");
    let server = demo_v2(&f);
    f.put("Reports/Test/Templates/Sheet/Ext/Template.xml","\u{feff}<?xml version=\"1.0\"?>\n<document xmlns=\"http://v8.1c.ru/8.2/data/spreadsheet\"/>");
    f.put(
        "Reports/Test/Templates/Schema/Ext/Template.xml",
        "<DataCompositionSchema><dataSet><name>Test</name></dataSet></DataCompositionSchema>",
    );
    let status = Runtime::new()
        .unwrap()
        .block_on(server.call("index_status", json!({})))
        .unwrap();
    assert_eq!(status["parsed_files"], 4);
    assert_eq!(status["errors"]["total"], 0);
}

#[test]
fn sqlite_restart_delta_and_full_verification() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("delta");
    let d = Folder::new("delta-cache");
    drop(demo_v2(&f));
    let open = || Server {
        dump: Some(Dump::open(&f.0).unwrap().with_index(&d.0)),
        ..Default::default()
    };
    let status = |s: &Server| rt.block_on(s.call("index_status", json!({}))).unwrap();
    let hits = |s: &Server, q: &str| {
        rt.block_on(s.call("search_code", json!({"query":q,"mode":"fts"})))
            .unwrap()["rows"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(status(&open())["unchanged_modules"], 0);
    // Совместимость с предыдущей схемой v3 без меток.
    let file = fs::read_dir(&d.0)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|p| {
            p.file_name().unwrap().to_string_lossy().starts_with("v3-")
                && p.extension().is_some_and(|ext| ext == "sqlite")
        })
        .unwrap();
    rusqlite::Connection::open(file)
        .unwrap()
        .execute_batch("DROP TABLE stamps;")
        .unwrap();
    let migrated = status(&open());
    assert_eq!(migrated["unchanged_xml"], 0);
    assert_eq!(migrated["reused"], 3);
    assert_eq!(migrated["reused_modules"], 2);
    let warm = status(&open());
    assert_eq!(warm["unchanged_xml"], 3);
    assert_eq!(warm["unchanged_modules"], 2);

    f.put("Catalogs/A.xml","<MetaDataObject><Catalog><Properties><Name>NewName</Name></Properties></Catalog></MetaDataObject>");
    f.put(MODULE, "Procedure Alpha()\nEndProcedure");
    let server = open();
    let delta = status(&server);
    assert_eq!(delta["unchanged_xml"], 2);
    assert_eq!(delta["reused"], 2);
    assert_eq!(delta["unchanged_modules"], 1);
    assert_eq!(delta["reused_modules"], 1);
    assert_eq!(hits(&server, "Alpha"), 1);
    assert_eq!(hits(&server, "Выполнить"), 0);
    assert_eq!(
        rt.block_on(server.call("find_object", json!({"query":"NewName"})))
            .unwrap()["total"],
        1
    );

    let path = f.0.join(MODULE);
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    f.put(MODULE, "Procedure Bravo()\nEndProcedure");
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    rt.block_on(server.call("reload_dump", json!({}))).unwrap();
    assert_eq!(status(&server)["unchanged_modules"], 0);
    assert_eq!(hits(&server, "Alpha"), 0);
    assert_eq!(hits(&server, "Bravo"), 1);
    drop(server);
    fs::rename(&path, f.0.join("Moved.bsl")).unwrap();
    fs::remove_file(f.0.join("Catalogs/A.xml")).unwrap();
    let server = open();
    assert_eq!(status(&server)["parsed_files"], 2);
    assert_eq!(hits(&server, "Bravo"), 1);
    assert_eq!(
        rt.block_on(server.call("go_to_definition", json!({"query":"Bravo"})))
            .unwrap()["rows"][0]["path"],
        "Moved.bsl"
    );
}

#[test]
fn lazy_graph_uses_its_own_sqlite_snapshot() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("lazy");
    let d = Folder::new("graph-cache");
    let memory = demo_v2(&f);
    let open = || Server {
        dump: Some(Dump::open(&f.0).unwrap().with_index(&d.0)),
        ..Default::default()
    };
    let call = |s: &Server, name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    let loaded = |s: &Server| call(s, "index_status", json!({}))["graph_loaded"].clone();
    let calls = |s: &Server| call(s, "method_calls", json!({"query":"Шаг"}));
    let def = |s: &Server| call(s, "go_to_definition", json!({"query":"шаг"}));
    let expected = calls(&memory);
    assert_eq!(expected["total"], 1);
    // Старый кеш v3 не содержит отдельных таблиц объявлений.
    let initial = open();
    assert_eq!(loaded(&initial), false);
    drop(initial);
    let db = fs::read_dir(&d.0)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name().unwrap().to_string_lossy().starts_with("v3-")
                && p.extension().is_some_and(|ext| ext == "sqlite")
        })
        .unwrap();
    rusqlite::Connection::open(db)
        .unwrap()
        .execute_batch("DROP TABLE declarations; DROP TABLE graph_modules;")
        .unwrap();
    let first = open();
    assert_eq!(def(&first), def(&memory));
    assert_eq!(loaded(&first), false);
    f.put(MODULE, "Procedure Replacement()\nEndProcedure");
    let second = open();
    assert_eq!(def(&second)["total"], 0);
    assert_eq!(loaded(&second), false);
    assert_eq!(def(&first)["total"], 1);
    assert_eq!(calls(&first), expected);
    assert_eq!(loaded(&first), true);
    for (tool, args) in [
        (
            "find_call_path",
            json!({"from":"Demo.Старт","to":"Service.EndRun"}),
        ),
        ("find_dead_code", json!({})),
    ] {
        assert_eq!(call(&first, tool, args.clone()), call(&memory, tool, args));
    }
    assert_eq!(calls(&first), expected);
    assert_eq!(calls(&second)["total"], 0);
    call(&first, "reload_dump", json!({}));
    assert_eq!(loaded(&first), false);
    assert_eq!(def(&first)["total"], 0);
    assert_eq!(calls(&first)["total"], 0);
}

#[test]
fn metadata_sections_survive_restart_and_refresh() {
    let rt = Runtime::new().unwrap();
    let dir = Folder::new("section-db");
    let f = Folder::new("section-a");
    let other = Folder::new("section-b");
    let populate = |root: &Folder, name: &str| {
        demo_v2(root);
        root.put("Catalogs/A.xml",&format!("<MetaDataObject><Catalog><Properties><Name>A</Name></Properties><ChildObjects><Attribute><Properties><Name>First</Name></Properties></Attribute><Attribute><Properties><Name>{name}</Name></Properties></Attribute><TabularSection><Properties><Name>Items</Name></Properties><ChildObjects><Attribute><Properties><Name>Amount</Name></Properties></Attribute></ChildObjects></TabularSection></ChildObjects></Catalog></MetaDataObject>"));
    };
    populate(&f, "Second");
    populate(&other, "Different");
    let open = |root: &Folder| Server {
        dump: Some(Dump::open(&root.0).unwrap().with_index(&dir.0)),
        ..Default::default()
    };
    let call = |s: &Server, name: &str, a| rt.block_on(s.call(name, a)).unwrap();
    let args = json!({"kind":"object","object_type":"Catalog","name":"A","section":"attributes","offset":1,"limit":1});
    let read = |s: &Server| call(s, "metadata_summary", args.clone());
    let first = read(&open(&f));
    assert_eq!(first["total"], 2);
    assert_eq!(first["attributes"][0]["name"], "Second");
    assert_eq!(read(&open(&other))["attributes"][0]["name"], "Different");
    let server = open(&f);
    assert_eq!(read(&server), first);
    let parts = call(
        &server,
        "get_object_structure",
        json!({"object_type":"Catalog","object_name":"A","section":"tabularParts"}),
    );
    assert_eq!(parts["tabularParts"][0]["attributes"][0]["name"], "Amount");
    assert!(parts.get("sha256").is_none());
    populate(&f, "NewFieldName");
    assert_eq!(read(&server)["attributes"][0]["name"], "NewFieldName");
    call(&server, "reload_dump", json!({}));
    let new = read(&server);
    assert_ne!(new["sha256"], first["sha256"]);
    assert_eq!(new, read(&open(&f)));
}

#[test]
fn declaration_freshness_and_bom() {
    let rt = Runtime::new().unwrap();
    for persistent in [false, true] {
        let f = Folder::new("freshness");
        let d = Folder::new("fresh-db");
        let mut s = demo_v2(&f);
        if persistent {
            s.dump = Some(Dump::open(&f.0).unwrap().with_index(&d.0))
        }
        f.put(
            MODULE,
            "\u{feff}#Область Публичные\nProcedure Hello()\nEndProcedure",
        );
        let call = |name: &str, a| rt.block_on(s.call(name, a)).unwrap();
        let find = || call("go_to_definition", json!({"query":"Hello"}));
        assert_eq!(find()["rows"][0]["line"], 2);
        assert_ne!(find()["rows"][0]["stale"], true);
        for (dir, n) in [
            ("CommonModules/Demo", 1),
            ("CommonModules/Demo/", 1),
            ("CommonModules/Dem", 0),
        ] {
            let page = call(
                "search_code",
                json!({"mode":"regex","query":"^#Область","path":dir}),
            );
            assert_eq!(page["rows"].as_array().unwrap().len(), n);
        }
        assert_eq!(
            call("read_module", json!({"path":MODULE,"limit":1}))["text"],
            "#Область Публичные"
        );
        f.put(MODULE, "\n\n\n\nProcedure Hello()\nEndProcedure");
        assert_eq!(find()["rows"][0]["stale"], true);
        assert_eq!(
            call("go_to_definition", json!({"query":"Hello","path":MODULE}))["rows"][0]["line"],
            5
        );
    }
}

#[test]
fn corrupted_index_names_file_and_recovery() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("broken");
    let d = Folder::new("broken-db");
    demo_v2(&f);
    let run = || {
        let s = Server {
            dump: Some(Dump::open(&f.0).unwrap().with_index(&d.0)),
            ..Default::default()
        };
        rt.block_on(s.call("index_status", json!({})))
    };
    run().unwrap();
    let path = fs::read_dir(&d.0)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name().unwrap().to_string_lossy().starts_with("v3-")
                && p.extension().unwrap() == "sqlite"
        })
        .unwrap();
    let data = fs::read(&path).unwrap();
    for bytes in [
        &data[..data.len() / 2],
        b"this is not a database".as_slice(),
    ] {
        fs::write(&path, bytes).unwrap();
        let e = run().unwrap_err();
        assert!(
            e.contains(&*path.file_name().unwrap().to_string_lossy()) && e.contains("удалить"),
            "{e}"
        );
    }
}

#[test]
fn local_argument_contract() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("schema");
    let s = demo_v2(&f);
    let session = rt.block_on(s.call("analysis_start", json!({}))).unwrap();
    let err=rt.block_on(s.call("analysis_batch",json!({"session":session["session"],"steps":[{"name":"search_code","arguments":{"limt":1}}]}))).unwrap_err();
    assert!(err.contains("search_code") && err.contains("limt"));
    for tool in Server::catalog(false, true) {
        for (k, v) in tool["inputSchema"]["properties"].as_object().unwrap() {
            assert!(
                v["description"].as_str().is_some_and(|x| !x.is_empty()),
                "{} {k}",
                tool["name"]
            );
        }
    }
    for (name, a, expected) in [
        ("reload_dump", json!({"limt":1}), "limt"),
        ("search_code", json!({"limit":1001}), "до 1000"),
        ("search_code", json!({"mode":"oops"}), "oops"),
        ("analyze_subsystems", json!({"action":"typo"}), "containing"),
        (
            "analyze_subsystems",
            json!({"action":"containing","object":"Missing"}),
            "Missing",
        ),
        (
            "find_event_subscriptions",
            json!({"name":"Missing","object_type":"Catalog"}),
            "Missing",
        ),
        (
            "find_event_subscriptions",
            json!({"name":"Missing"}),
            "Missing",
        ),
        (
            "find_event_subscriptions",
            json!({"name":"A","object_type":"Document"}),
            "Document.A",
        ),
        (
            "find_data_path",
            json!({"from":"Catalog.A","to":"Catalog.Missing"}),
            "Catalog.Missing",
        ),
        ("extract_queries", json!({"table":" "}), "table"),
        ("method_calls", json!({"query":"Шаг","path":""}), "path"),
        ("role_rights", json!({"role":""}), "role"),
        (
            "search_code",
            json!({"query":"Шаг","category":""}),
            "category",
        ),
    ] {
        let err = rt.block_on(s.call(name, a)).unwrap_err();
        assert!(err.contains(expected), "{name} {err}");
    }
}

#[test]
fn table_filters_and_object_properties() {
    let rt = Runtime::new().unwrap();
    let f = Folder::new("properties");
    let s = demo_v2(&f);
    f.put(
        "CommonModules/R/Ext/Module.bsl",
        r#"Q.Text = "ВЫБРАТЬ * ИЗ РегистрНакопления.Товары.Остатки()";"#,
    );
    for (kind, props, children) in [
        (
            "DefinedType",
            "<Type><Type>cfg:CatalogRef.A</Type><Type>xs:string</Type></Type>",
            "",
        ),
        ("Constant", "<Type><Type>cfg:CatalogRef.B</Type></Type>", ""),
        (
            "Document",
            "<BasedOn><Item>Document.Order</Item></BasedOn>",
            "<Template>Print</Template>",
        ),
        (
            "WebService",
            "",
            "<Operation><Properties><Name>Get</Name><ProcedureName>Load</ProcedureName></Properties></Operation>",
        ),
        (
            "HTTPService",
            "",
            "<URLTemplate><Properties><Template>/orders</Template></Properties></URLTemplate>",
        ),
    ] {
        f.put(&format!("{kind}s/X.xml"),&format!("<MetaDataObject><{kind}><Properties><Name>X</Name>{props}</Properties><ChildObjects>{children}</ChildObjects></{kind}></MetaDataObject>"));
    }
    let summary = |kind: &str| {
        rt.block_on(s.call(
            "metadata_summary",
            json!({"kind":"object","object_type":kind,"name":"X"}),
        ))
        .unwrap()
    };
    assert_eq!(summary("Constant")["types"][0], "cfg:CatalogRef.B");
    assert_eq!(summary("DefinedType")["types"].as_array().unwrap().len(), 2);
    assert_eq!(summary("Document")["based_on"][0], "Document.Order");
    assert_eq!(summary("Document")["templates"][0], "Print");
    assert_eq!(summary("WebService")["operations"][0]["procedure"], "Load");
    assert_eq!(summary("HTTPService")["templates"], json!([]));
    assert_eq!(
        summary("HTTPService")["url_templates"][0]["template"],
        "/orders"
    );
    for (table, n) in [
        ("Catalog.Тест", 1),
        ("AccumulationRegister.Товары", 1),
        ("РегистрНакопления.Товары.Остатки", 1),
        ("РегистрНакопления.Товар", 0),
    ] {
        assert_eq!(
            rt.block_on(s.call("extract_queries", json!({"table":table})))
                .unwrap()["total"],
            n,
            "{table}"
        );
    }
}
