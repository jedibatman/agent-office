//! Helpers for tests that spawn `agent-office service run` on a temporary
//! home and talk to it over its socket with a small HTTP/1.1 client.
//!
//! Every service uses a home under a short temporary folder in `/tmp` (so
//! the socket path stays well under the 103-byte limit) and port 0.

#![allow(dead_code)]

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use agent_office::paths;
use serde_json::{Value, json};
use tempfile::TempDir;

pub const SESSION: &str = "session-a";
pub const TOKEN_HEADER: &str = "X-Agent-Office-Token";
const READY_TIMEOUT: Duration = Duration::from_secs(20);
const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// A short temporary folder under `/tmp`.
pub fn short_tmp() -> TempDir {
    tempfile::Builder::new()
        .prefix("ao")
        .tempdir_in("/tmp")
        .unwrap()
}

pub struct Reply {
    pub status: u16,
    pub body: Value,
}

/// A service process on its own temporary home. Killed when dropped.
pub struct Service {
    tmp: TempDir,
    pub home: PathBuf,
    envs: Vec<(String, String)>,
    child: Option<Child>,
}

impl Service {
    /// A service on a new home, started and ready.
    pub fn start() -> Self {
        Self::start_with(&[])
    }

    pub fn start_with(envs: &[(&str, &str)]) -> Self {
        let mut s = Self::new(envs);
        s.launch();
        s
    }

    /// A home that no service has started on yet. The home folder itself
    /// is not created, so the service must make it.
    pub fn new(envs: &[(&str, &str)]) -> Self {
        let tmp = short_tmp();
        let home = tmp.path().join("h");
        Self {
            tmp,
            home,
            envs: envs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            child: None,
        }
    }

    pub fn tmp(&self) -> &Path {
        self.tmp.path()
    }

    /// Starts the service and waits until it answers `/ping`.
    pub fn launch(&mut self) {
        let child = self.spawn("service.log");
        self.child = Some(child);
        self.wait_ready();
    }

    /// Spawns `service run` on this home, appending its stderr to
    /// `<tmp>/<log>`. Does not wait.
    pub fn spawn(&self, log: &str) -> Child {
        spawn_service(&self.home, &self.tmp.path().join(log), &self.envs)
    }

    pub fn pid(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    fn wait_ready(&mut self) {
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if let Some(status) = self.child.as_mut().unwrap().try_wait().unwrap() {
                panic!("service exited early ({status}): {}", self.log());
            }
            if let Ok(token) = fs::read_to_string(self.token_path())
                && let Ok(reply) =
                    try_request(&self.socket(), "GET", "/ping", Some(token.trim()), None)
                && reply.status == 200
            {
                return;
            }
            assert!(Instant::now() < deadline, "service never became ready");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kills the service and waits for it to exit.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Sends the service SIGTERM and waits up to `limit` for it to exit.
    pub fn terminate(&mut self, limit: Duration) -> ExitStatus {
        let mut child = self.child.take().expect("the service is running");
        let pid = i32::try_from(child.id()).unwrap();
        // SAFETY: kill has no memory preconditions; the pid is our child.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        wait_exit(&mut child, limit)
    }

    pub fn restart(&mut self) {
        self.stop();
        self.launch();
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.tmp.path().join("service.log")).unwrap_or_default()
    }

    pub fn socket(&self) -> PathBuf {
        paths::socket_path(&self.home).unwrap()
    }

    pub fn token_path(&self) -> PathBuf {
        paths::token_path(&self.home)
    }

    pub fn token(&self) -> String {
        fs::read_to_string(self.token_path())
            .unwrap()
            .trim()
            .to_owned()
    }

    pub fn info(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(paths::service_json_path(&self.home)).unwrap())
            .unwrap()
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&Value>,
    ) -> Reply {
        try_request(&self.socket(), method, path, token, body).unwrap()
    }

    pub fn get(&self, path: &str) -> Reply {
        self.request("GET", path, Some(&self.token()), None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Reply {
        self.request("POST", path, Some(&self.token()), Some(body))
    }

    pub fn patch(&self, path: &str, body: &Value) -> Reply {
        self.request("PATCH", path, Some(&self.token()), Some(body))
    }

    pub fn delete(&self, path: &str, body: &Value) -> Reply {
        self.request("DELETE", path, Some(&self.token()), Some(body))
    }

    /// Publishes a page of the given type and data for `session`.
    pub fn publish_page(&self, id: &str, page_type: &str, data: Value, session: &str) -> Reply {
        self.post(
            "/pages",
            &json!({
                "id": id,
                "page_type": page_type,
                "title": "A Page",
                "data": data,
                "session": session,
                "folder": "/work/project",
                "records_dir": "/work/config",
            }),
        )
    }

    /// Publishes an empty checks page for `session`; returns its version.
    pub fn publish(&self, id: &str, session: &str) -> u64 {
        let reply = self.publish_page(id, "checks", json!({}), session);
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["version"].as_u64().unwrap()
    }

    /// Submits a message to version 1 of `page`; returns the answer id.
    pub fn message(&self, page: &str, client_id: &str) -> String {
        let reply = self.post(
            "/answers",
            &json!({
                "page": page,
                "version": 1,
                "kind": "message",
                "client_id": client_id,
                "data": {"text": "hello"},
            }),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["id"].as_str().unwrap().to_owned()
    }

    /// Pairs a browser over loopback TCP; returns its `ao_session` token.
    pub fn pair_browser(&self) -> String {
        let reply = self.post("/pair-codes", &json!({}));
        assert_eq!(reply.status, 200, "{}", reply.body);
        let code = reply.body["code"].as_str().unwrap().to_owned();
        let reply = self.browser("POST", "/api/pair", None, &json!({"code": code}));
        assert_eq!(reply.status, 204, "{}", reply.text());
        let cookie = reply.header("set-cookie").unwrap();
        let first = cookie.split(';').next().unwrap();
        first.strip_prefix("ao_session=").unwrap().to_owned()
    }

    /// Submits a person-made message to `version` of `page` through the
    /// browser API, as the owner would; returns the answer id.
    pub fn person_message(
        &self,
        cookie: &str,
        page: &str,
        version: u32,
        client_id: &str,
    ) -> String {
        let reply = self.browser(
            "POST",
            &format!("/api/pages/{page}/answers"),
            Some(cookie),
            &json!({"version": version, "kind": "message", "client_id": client_id,
                    "data": {"text": "from the owner"}}),
        );
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()["id"].as_str().unwrap().to_owned()
    }

    /// One browser request with the `Host`, `Origin` and `X-Agent-Office`
    /// headers the app sends, and the session cookie if given.
    pub fn browser(&self, method: &str, path: &str, cookie: Option<&str>, body: &Value) -> Raw {
        let port = self.info()["port"].as_u64().unwrap() as u16;
        let host = format!("127.0.0.1:{port}");
        let origin = format!("http://{host}");
        let cookie = cookie.map(|c| format!("ao_session={c}"));
        let mut headers = vec![("Origin", origin.as_str()), ("X-Agent-Office", "1")];
        if let Some(cookie) = &cookie {
            headers.push(("Cookie", cookie));
        }
        let body = serde_json::to_vec(body).unwrap();
        tcp_raw(port, method, path, Some(&host), &headers, Some(&body))
    }

    pub fn events(&self) -> Events {
        Events::open(&self.socket(), &self.token())
    }

    /// An `/events` subscriber that names `session`, so it counts as a
    /// connected wait for it.
    pub fn events_for(&self, session: &str) -> Events {
        Events::open_path(
            &self.socket(),
            &self.token(),
            &format!("/events?session={session}"),
        )
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn spawn_service(home: &Path, log: &Path, envs: &[(String, String)]) -> Child {
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_agent-office"));
    cmd.args(["service", "run"])
        .env("AGENT_OFFICE_HOME", home)
        .env("AGENT_OFFICE_PORT", "0")
        .env_remove("AGENT_OFFICE_TEST_HOOKS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(log));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.spawn().unwrap()
}

/// Waits up to `limit` for `child` to exit.
pub fn wait_exit(child: &mut Child, limit: Duration) -> ExitStatus {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("process did not exit in time");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// One request over the socket, with `Connection: close`.
pub fn try_request(
    socket: &Path,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> std::io::Result<Reply> {
    let stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    let mut headers = Vec::new();
    if let Some(t) = token {
        headers.push((TOKEN_HEADER, t));
    }
    let body = body.map(|b| serde_json::to_vec(b).unwrap());
    let (status, raw) = http(stream, method, path, &headers, body.as_deref())?;
    Ok(Reply {
        status,
        body: serde_json::from_slice(&raw).unwrap_or(Value::Null),
    })
}

/// One request over loopback TCP, with the `Host` the service accepts.
pub fn tcp_request(port: u16, method: &str, path: &str) -> Reply {
    let host = format!("127.0.0.1:{port}");
    let raw = tcp_raw(port, method, path, Some(&host), &[], None);
    Reply {
        status: raw.status,
        body: raw.json(),
    }
}

/// A reply with its headers.
pub struct Raw {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Raw {
    /// Every value of the header `name` (any case), in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .collect()
    }

    /// The one value of the header `name`, if present.
    pub fn header(&self, name: &str) -> Option<&str> {
        let values = self.all(name);
        assert!(values.len() <= 1, "{name} sent {} times", values.len());
        values.first().copied()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// One request over loopback TCP with the given `Host` (none if `None`)
/// and headers.
pub fn tcp_raw(
    port: u16,
    method: &str,
    path: &str,
    host: Option<&str>,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Raw {
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
    http_raw(stream, method, path, host, headers, body).unwrap()
}

/// Writes one HTTP/1.1 request with `Host: localhost` and reads the whole
/// reply.
pub fn http<S: Read + Write>(
    stream: S,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> std::io::Result<(u16, Vec<u8>)> {
    let raw = http_raw(stream, method, path, Some("localhost"), headers, body)?;
    Ok((raw.status, raw.body))
}

/// Writes one HTTP/1.1 request and reads the whole reply, headers
/// included.
pub fn http_raw<S: Read + Write>(
    mut stream: S,
    method: &str,
    path: &str,
    host: Option<&str>,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> std::io::Result<Raw> {
    let mut head = format!("{method} {path} HTTP/1.1\r\n");
    if let Some(host) = host {
        head.push_str(&format!("Host: {host}\r\n"));
    }
    head.push_str("Connection: close\r\n");
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            b.len()
        ));
    }
    head.push_str("\r\n");
    // One write, so a small body reaches the service with its head: a
    // route that refuses before reading the body then leaves nothing
    // unread, and closing doesn't reset the connection under the reply.
    let mut request = head.into_bytes();
    request.extend_from_slice(body.unwrap_or_default());
    // The service may refuse an oversized body before reading all of it
    // and close its side; its reply is still there to read. macOS reports
    // that closed side as any of these.
    let sent = stream.write_all(&request);
    if let Err(e) = sent
        && !matches!(
            e.kind(),
            std::io::ErrorKind::BrokenPipe
                | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::NotConnected
        )
    {
        return Err(e);
    }
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("reply has no header end");
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    let headers: Vec<(String, String)> = head
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let rest = &raw[split + 4..];
    let chunked = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked")
    });
    let body = if chunked {
        let mut reader = BufReader::new(rest);
        let mut out = Vec::new();
        while let Some(chunk) = read_chunk(&mut reader)? {
            out.extend(chunk);
        }
        out
    } else {
        rest.to_vec()
    };
    Ok(Raw {
        status,
        headers,
        body,
    })
}

/// Reads one chunk of a chunked body; `None` at the last chunk.
fn read_chunk<R: BufRead>(reader: &mut R) -> std::io::Result<Option<Vec<u8>>> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let size = usize::from_str_radix(line.trim().split(';').next().unwrap(), 16)
        .map_err(std::io::Error::other)?;
    if size == 0 {
        return Ok(None);
    }
    let mut chunk = vec![0; size];
    reader.read_exact(&mut chunk)?;
    let mut crlf = [0; 2];
    reader.read_exact(&mut crlf)?;
    Ok(Some(chunk))
}

/// One server-sent event.
#[derive(Debug)]
pub struct Frame {
    pub id: Option<String>,
    pub data: Value,
}

/// A reader for `GET /events` on the socket or `GET /api/events` over TCP.
pub struct Events {
    reader: BufReader<Box<dyn Read + Send>>,
    pending: String,
}

impl Events {
    /// Connects to the socket and reads the reply head, so the
    /// subscription is live when this returns.
    pub fn open(socket: &Path, token: &str) -> Self {
        Self::open_path(socket, token, "/events")
    }

    /// Like `open`, for a path such as `/events?session=<id>`.
    pub fn open_path(socket: &Path, token: &str, path: &str) -> Self {
        let mut stream = UnixStream::connect(socket).unwrap();
        stream.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\n{TOKEN_HEADER}: {token}\r\n\r\n"
        )
        .unwrap();
        Self::read_head(Box::new(stream))
    }

    /// Connects over loopback TCP as the browser does (the right `Host`,
    /// `X-Agent-Office: 1` and the session cookie) and reads the reply
    /// head.
    pub fn open_tcp(port: u16, session: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
        write!(
            stream,
            "GET /api/events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Agent-Office: 1\r\nCookie: ao_session={session}\r\n\r\n"
        )
        .unwrap();
        Self::read_head(Box::new(stream))
    }

    fn read_head(stream: Box<dyn Read + Send>) -> Self {
        let mut reader = BufReader::new(stream);
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.contains(" 200 "), "events stream refused: {status}");
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
        }
        Self {
            reader,
            pending: String::new(),
        }
    }

    /// The next event on the stream.
    pub fn next(&mut self) -> Frame {
        loop {
            if let Some(end) = self.pending.find("\n\n") {
                let text: String = self.pending.drain(..end + 2).collect();
                let mut id = None;
                let mut data = String::new();
                for line in text.lines() {
                    if let Some(v) = line.strip_prefix("id:") {
                        id = Some(v.trim_start().to_owned());
                    } else if let Some(v) = line.strip_prefix("data:") {
                        data.push_str(v.trim_start());
                    }
                }
                if data.is_empty() {
                    continue; // a comment or keep-alive
                }
                return Frame {
                    id,
                    data: serde_json::from_str(&data).unwrap(),
                };
            }
            let chunk = read_chunk(&mut self.reader)
                .unwrap()
                .expect("events stream ended");
            self.pending.push_str(&String::from_utf8(chunk).unwrap());
        }
    }
}

/// Opens the service's database directly (WAL lets it share with the
/// running service).
pub fn db(home: &Path) -> rusqlite::Connection {
    ao_core::open(&paths::db_path(home)).unwrap()
}

/// The mode bits of a file or folder.
pub fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

pub fn read_file(path: &Path) -> String {
    let mut s = String::new();
    File::open(path).unwrap().read_to_string(&mut s).unwrap();
    s
}
