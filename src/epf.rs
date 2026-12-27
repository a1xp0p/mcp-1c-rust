//! Одноразовое сопряжение с MCPConnector.epf. Слушатель доступен только на IPv4 loopback.
//! Возможности ограничены маршрутами чтения из http.rs. Сеанс не сохраняется на диске.
use super::*;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::oneshot;
use uuid::Uuid;

struct Pending {
    task: Value,
    issued: bool,
    reply: oneshot::Sender<Result<Value>>,
}
struct State {
    code: Option<String>,
    expires: Instant,
    session: String,
    identity: String,
    pending: Option<Pending>,
}
#[derive(Clone)]
pub struct Bridge(Arc<Mutex<State>>);
fn token() -> String {
    Uuid::new_v4().simple().to_string()
}
impl Bridge {
    pub fn start(port: u16) -> Result<(Self, u16, String)> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|_| "Порт EPF занят")?;
        let port = listener.local_addr().map_err(|_| "Ошибка порта")?.port();
        listener
            .set_nonblocking(true)
            .map_err(|_| "Ошибка сокета")?;
        let code = token();
        let state = Arc::new(Mutex::new(State {
            code: Some(code.clone()),
            expires: Instant::now() + Duration::from_secs(300),
            session: String::new(),
            identity: String::new(),
            pending: None,
        }));
        let weak = Arc::downgrade(&state);
        std::thread::spawn(move || {
            while weak.strong_count() > 0 {
                if let Ok((mut socket, _)) = listener.accept() {
                    // В Windows сокет может унаследовать неблокирующий режим слушателя.
                    // Дожидаемся тела даже при раздельной доставке заголовков и JSON.
                    if socket.set_nonblocking(false).is_err() {
                        continue;
                    }
                    let timeout = Some(Duration::from_secs(5));
                    let _ = socket.set_read_timeout(timeout);
                    let _ = socket.set_write_timeout(timeout);
                    let response =
                        receive(&mut socket, port).and_then(|(method, path, bearer, body)| {
                            let state = weak.upgrade().ok_or(410u16)?;
                            let mut s = state.lock().map_err(|_| 500u16)?;
                            s.handle(&method, &path, &bearer, body)
                        });
                    let (status, bytes) = match response {
                        Ok(Some(v)) => (200, v.to_string()),
                        Ok(None) => (204, String::new()),
                        Err(n) => (n, String::new()),
                    };
                    let _ = write!(
                        socket,
                        "HTTP/1.1 {status} {}\r\nCache-Control: no-store\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{bytes}",
                        if status == 200 { "OK" } else { "Response" },
                        bytes.len()
                    );
                } else {
                    std::thread::sleep(Duration::from_millis(40))
                }
            }
        });
        Ok((Self(state), port, code))
    }
    pub fn paired(&self) -> bool {
        self.0.lock().is_ok_and(|s| !s.session.is_empty())
    }
    pub fn close(&self) {
        if let Ok(mut s) = self.0.lock() {
            s.code = None;
            s.session.clear();
            s.pending = None
        }
    }
    pub(crate) async fn exchange(
        &self,
        route: &str,
        path: &str,
        post: bool,
        a: &Value,
    ) -> Result<Value> {
        let (tx, rx) = oneshot::channel();
        {
            let mut s = self.0.lock().map_err(|_| "Ошибка EPF")?;
            if s.session.is_empty() {
                return Err("Подключите обработку EPF".into());
            }
            if s.pending.as_ref().is_some_and(|p| !p.reply.is_closed()) {
                return Err("EPF занят".into());
            }
            let until = OffsetDateTime::now_utc() + Duration::from_secs(60);
            let mut task = json!({"id":token(),"capability":format!("community.{route}"),"method":if post{"POST"}else{"GET"},"path":path,"execute_before":until.format(&Rfc3339).unwrap(),"collect_before":(until+Duration::from_secs(60)).format(&Rfc3339).unwrap()});
            if post {
                task["body"] = a.clone()
            } else if a.get("object_type").is_some() {
                task["object_type"] = a["object_type"].clone();
                task["object_name"] = a["object_name"].clone()
            }
            s.pending = Some(Pending {
                task,
                issued: false,
                reply: tx,
            });
        }
        tokio::time::timeout(Duration::from_secs(60), rx)
            .await
            .map_err(|_| "Нет ответа от EPF")?
            .map_err(|_| "Сеанс EPF завершён")?
    }
}
impl State {
    fn handle(
        &mut self,
        method: &str,
        path: &str,
        key: &str,
        b: Value,
    ) -> std::result::Result<Option<Value>, u16> {
        if method == "POST" && path == "/pair" {
            if self.code.as_deref() != Some(key) || Instant::now() >= self.expires {
                return Err(401);
            }
            let identity = b["identity"]
                .as_str()
                .filter(|v| !v.trim().is_empty() && v.len() <= 1024)
                .ok_or(400u16)?;
            if b["protocol"] != 1 {
                return Err(400);
            }
            self.identity = identity.to_owned();
            self.code = None;
            self.session = token() + &token();
            let capabilities:Vec<_>="metadata configuration version query object subsystems form validate-query count storage eventlog".split_whitespace().map(|s|format!("community.{s}")).collect();
            return Ok(Some(
                json!({"protocol":1,"identity":identity,"session":self.session,"capabilities":capabilities,"wait_timeout_seconds":60,"effective_default_wait_timeout_seconds":60}),
            ));
        }
        if self.session.is_empty() || key != self.session {
            return Err(401);
        }
        if method == "DELETE" && path == "/session" {
            self.session.clear();
            self.pending = None;
            return Ok(None);
        }
        if method != "POST" || b["identity"] != self.identity {
            return Err(409);
        }
        if path == "/poll" {
            if let Some(p) = &mut self.pending
                && !p.issued
                && !p.reply.is_closed()
            {
                p.issued = true;
                return Ok(Some(p.task.clone()));
            }
            return Ok(None);
        }
        let id = path.strip_prefix("/result/").ok_or(404u16)?;
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| p.issued && p.task["id"] == id)
        {
            return Err(409);
        }
        let status = b["status"].as_u64().ok_or(400u16)?;
        let result = if status == 200 && b["body"].is_object() && b["body"]["error"].is_null() {
            Ok(b["body"].clone())
        } else {
            Err(format!("EPF отклонил запрос ({status})"))
        };
        let _ = self.pending.take().unwrap().reply.send(result);
        Ok(None)
    }
}
// Один запрос на соединение. Запрещаем обращения из браузера и неоднозначную длину тела.
fn receive(
    socket: &mut TcpStream,
    port: u16,
) -> std::result::Result<(String, String, String, Value), u16> {
    let mut data = vec![];
    let mut buf = [0; 8192];
    let start = Instant::now();
    loop {
        if start.elapsed() > Duration::from_secs(10) {
            return Err(408);
        }
        let n = socket.read(&mut buf).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        data.extend_from_slice(&buf[..n]);
        if data.windows(4).any(|s| s == b"\r\n\r\n") {
            break;
        }
        if data.len() > 16384 {
            return Err(413);
        }
    }
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut r = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(pos) = r.parse(&data).map_err(|_| 400u16)? else {
        return Err(400);
    };
    let header = |k: &str| {
        r.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(k))
            .and_then(|h| std::str::from_utf8(h.value).ok())
    };
    if header("Host") != Some(&format!("127.0.0.1:{port}"))
        || header("Origin").is_some()
        || header("Transfer-Encoding").is_some()
        || r.headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("content-length"))
            .count()
            > 1
    {
        return Err(403);
    }
    let key = header("Authorization")
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(401u16)?
        .to_owned();
    let method = r.method.ok_or(400u16)?.to_owned();
    let path = r.path.ok_or(400u16)?.to_owned();
    let len = header("Content-Length")
        .unwrap_or("0")
        .parse::<usize>()
        .map_err(|_| 400u16)?;
    if len > 16 * 1024 * 1024 || data.len() > pos + len {
        return Err(413);
    }
    let size = data.len();
    data.resize(pos + len, 0);
    socket.read_exact(&mut data[size..]).map_err(|_| 400u16)?;
    let raw = &data[pos..];
    let value = if len == 0 {
        json!({})
    } else {
        serde_json::from_slice(raw.strip_prefix(&[239, 187, 191]).unwrap_or(raw))
            .map_err(|_| 400u16)?
    };
    Ok((method, path, key, value))
}
