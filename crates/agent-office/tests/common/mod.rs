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

#[path = "../../../ao-core/tests/common/images.rs"]
pub mod images;

pub mod hooks;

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

/// A `service run` process. Killed when dropped, so a test that panics leaves
/// none running.
pub struct ServiceProcess(Child);

impl std::ops::Deref for ServiceProcess {
    type Target = Child;

    fn deref(&self) -> &Child {
        &self.0
    }
}

impl std::ops::DerefMut for ServiceProcess {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}

impl Drop for ServiceProcess {
    fn drop(&mut self) {
        // Neither does anything to a process that was already waited for.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A service on its own temporary home. Its process is killed when it is
/// dropped.
pub struct Service {
    tmp: TempDir,
    pub home: PathBuf,
    envs: Vec<(String, String)>,
    child: Option<ServiceProcess>,
    /// The program run as the service; the built binary when `None`.
    program: Option<PathBuf>,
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
            program: None,
        }
    }

    /// Runs `program` as the service instead of the built binary.
    pub fn with_program(mut self, program: PathBuf) -> Self {
        self.program = Some(program);
        self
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
    pub fn spawn(&self, log: &str) -> ServiceProcess {
        let program = self
            .program
            .clone()
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_agent-office")));
        spawn_service_from(&program, &self.home, &self.tmp.path().join(log), &self.envs)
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
        drop(self.child.take());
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

    /// Waits up to `limit` for the service to exit on its own.
    pub fn wait_exit(&mut self, limit: Duration) -> ExitStatus {
        let mut child = self.child.take().expect("the service is running");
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

    /// `POST /assets` with `image` as the raw body. Its `Content-Type` says
    /// JSON, as every test request's does; the route must not care.
    pub fn upload(&self, token: Option<&str>, image: &[u8]) -> Reply {
        let stream = UnixStream::connect(self.socket()).unwrap();
        stream.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
        let headers: Vec<_> = token.map(|t| (TOKEN_HEADER, t)).into_iter().collect();
        let (status, raw) = http(stream, "POST", "/assets", &headers, Some(image)).unwrap();
        Reply {
            status,
            body: serde_json::from_slice(&raw).unwrap_or(Value::Null),
        }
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
        // Before its folder goes.
        self.stop();
    }
}

pub fn spawn_service(home: &Path, log: &Path, envs: &[(String, String)]) -> ServiceProcess {
    spawn_service_from(
        Path::new(env!("CARGO_BIN_EXE_agent-office")),
        home,
        log,
        envs,
    )
}

/// The test user's folder for a service on `home`: `<home>/../user`. Test
/// services run with it as `HOME` unless a test sets another, so nothing
/// they do reaches the real `~/Applications`, `~/Library` or `~/.local/bin`.
pub fn user_home(home: &Path) -> PathBuf {
    home.parent().unwrap().join("user")
}

/// The installed app's `agent-office` for a service on `home`, under
/// [`user_home`].
pub fn installed_binary(home: &Path) -> PathBuf {
    user_home(home).join("Applications/Agent Office.app/Contents/MacOS/agent-office")
}

/// [`spawn_service`] running `program` as the binary, with `HOME` set to
/// [`user_home`] unless `envs` sets it.
pub fn spawn_service_from(
    program: &Path,
    home: &Path,
    log: &Path,
    envs: &[(String, String)],
) -> ServiceProcess {
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    let mut cmd = Command::new(program);
    cmd.args(["service", "run"])
        .env("AGENT_OFFICE_HOME", home)
        .env("HOME", user_home(home))
        .env("AGENT_OFFICE_PORT", "0")
        .env_remove("AGENT_OFFICE_TEST_HOOKS")
        // A run the service reopens inherits its environment, and its hooks
        // must not report the desktop session the tests run in.
        .env_remove("CLAUDE_CODE_HOST_SESSION_ID")
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .stdin(Stdio::null())
        // Both in the log, as launchd keeps them.
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    ServiceProcess(cmd.spawn().unwrap())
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
    // A connection closed with some of the request unread is reset; what
    // arrived of the reply is read first, so accept the reset only if the
    // reply is whole.
    let reset = match stream.read_to_end(&mut raw) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset && !raw.is_empty() => Some(e),
        Err(e) => return Err(e),
    };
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
        let length = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, v)| v.parse().unwrap());
        if let Some(e) = reset
            && rest.len() != length
        {
            return Err(e);
        }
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

    /// The next event on the stream. Keep-alives don't count, so a test
    /// for an event that never comes fails.
    pub fn next(&mut self) -> Frame {
        let deadline = Instant::now() + IO_TIMEOUT;
        loop {
            assert!(Instant::now() < deadline, "no event came");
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

// The confirm dialog's stand-in.

/// The stand-in for `osascript` (`AGENT_OFFICE_OSASCRIPT`).
pub const FAKE_DIALOG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-osascript.sh"
);

/// The fake dialog for a test service: its mode file and log in a folder
/// of their own (see `fake-osascript.sh`). With no answer set it cancels.
pub struct FakeDialog {
    dir: TempDir,
}

impl FakeDialog {
    pub fn new() -> Self {
        Self { dir: short_tmp() }
    }

    fn log(&self) -> PathBuf {
        self.dir.path().join("dialog.log")
    }

    fn mode_file(&self) -> PathBuf {
        self.dir.path().join("dialog.mode")
    }

    /// The variables that make a service show this fake instead of a real
    /// dialog: test hooks on, `AGENT_OFFICE_OSASCRIPT`, `AO_DIALOG_LOG` and
    /// `AO_DIALOG_MODE`.
    pub fn envs(&self) -> Vec<(String, String)> {
        let text = |p: PathBuf| p.to_str().unwrap().to_owned();
        vec![
            ("AGENT_OFFICE_TEST_HOOKS".to_owned(), "1".to_owned()),
            ("AGENT_OFFICE_OSASCRIPT".to_owned(), FAKE_DIALOG.to_owned()),
            ("AO_DIALOG_LOG".to_owned(), text(self.log())),
            ("AO_DIALOG_MODE".to_owned(), text(self.mode_file())),
        ]
    }

    /// Sets what the fake does next: `turn-on`, `cancel` or `slow <s>`.
    pub fn answer(&self, mode: &str) {
        fs::write(self.mode_file(), mode).unwrap();
    }

    /// The argv of each dialog shown, in order.
    pub fn shown(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Default for FakeDialog {
    fn default() -> Self {
        Self::new()
    }
}

/// A service with the fake dialog, plus `more`, started and ready.
pub fn dialog_service(dialog: &FakeDialog, more: &[(String, String)]) -> Service {
    let mut envs = dialog.envs();
    envs.extend_from_slice(more);
    Service::start_with(&env_refs(&envs))
}

/// The stored update mode and channel (`None` until one is picked).
pub fn update_setting(home: &Path) -> (String, Option<String>) {
    db(home)
        .query_row(
            "SELECT mode, channel FROM update_setting WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

// The update feed: a local server, the test key and fake releases.

/// The stand-in for `codesign` (`AGENT_OFFICE_TEST_CODESIGN`).
pub const FAKE_CODESIGN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-codesign.sh"
);
/// The stand-in for `launchctl` and `lsregister`
/// (`AGENT_OFFICE_TEST_LAUNCHCTL`).
pub const FAKE_LAUNCHCTL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-launchctl.sh"
);

/// The variables a test service needs to install from `feed`: test hooks,
/// the feed, the test key and the fake `codesign`, then `more`.
pub fn update_envs(feed: &FeedServer, more: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut envs = vec![
        ("AGENT_OFFICE_TEST_HOOKS".to_owned(), "1".to_owned()),
        ("AGENT_OFFICE_TEST_FEED_URL".to_owned(), feed.url()),
        (
            "AGENT_OFFICE_TEST_UPDATE_PUBKEY".to_owned(),
            test_key_pub().to_str().unwrap().to_owned(),
        ),
        (
            "AGENT_OFFICE_TEST_CODESIGN".to_owned(),
            FAKE_CODESIGN.to_owned(),
        ),
    ];
    envs.extend(more.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
    envs
}

/// `envs` as the pairs `Service::start_with` takes.
pub fn env_refs(envs: &[(String, String)]) -> Vec<(&str, &str)> {
    envs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// The committed feed fixtures and test key.
pub fn feed_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/feed")
}

/// The test public key file (`AGENT_OFFICE_TEST_UPDATE_PUBKEY`).
pub fn test_key_pub() -> PathBuf {
    feed_fixtures().join("test-key.pub")
}

/// Signs `bytes` with the committed test key, as a `.minisig` file's text.
pub fn sign_with_test_key(bytes: &[u8]) -> String {
    let text = fs::read_to_string(feed_fixtures().join("test-key.key")).unwrap();
    let sk_box = minisign::SecretKeyBox::from_string(&text).unwrap();
    let sk = minisign::SecretKey::from_unencrypted_box(sk_box).unwrap();
    minisign::sign(None, &sk, bytes, None, None)
        .unwrap()
        .to_string()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What the feed server does with the requests it gets.
#[derive(Default)]
struct FeedState {
    /// Every request path, in order.
    requests: Vec<String>,
    /// Paths answered only after a delay.
    slow: std::collections::HashMap<String, Duration>,
    /// Paths answered 404 even when the file exists.
    missing: std::collections::HashSet<String>,
    /// Paths answered without a `Content-Length` (the body ends when the
    /// connection closes).
    no_length: std::collections::HashSet<String>,
    /// Paths answered with a 302 to another path.
    redirects: std::collections::HashMap<String, String>,
}

/// A folder served over HTTP/1.1 on `127.0.0.1`, from a thread.
pub struct FeedServer {
    pub port: u16,
    state: std::sync::Arc<std::sync::Mutex<FeedState>>,
}

impl FeedServer {
    /// The base URL, for `AGENT_OFFICE_TEST_FEED_URL`.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// Every path requested so far, such as `/update-feed/prerelease.json`.
    pub fn requests(&self) -> Vec<String> {
        self.state.lock().unwrap().requests.clone()
    }

    /// Delays the answer for `path` by `delay`.
    pub fn slow(&self, path: &str, delay: Duration) {
        self.state
            .lock()
            .unwrap()
            .slow
            .insert(path.to_owned(), delay);
    }

    /// Answers 404 for `path`.
    pub fn missing(&self, path: &str) {
        self.state.lock().unwrap().missing.insert(path.to_owned());
    }

    /// Answers `path` with a 302 whose `Location` is `to` (a path).
    pub fn redirect(&self, path: &str, to: &str) {
        self.state
            .lock()
            .unwrap()
            .redirects
            .insert(path.to_owned(), to.to_owned());
    }

    /// Answers `path` without a `Content-Length`.
    pub fn no_length(&self, path: &str) {
        self.state.lock().unwrap().no_length.insert(path.to_owned());
    }
}

/// Serves `dir`: a GET for `/<path>` answers the file at `dir/<path>`, or
/// 404 when there is none. Each request is logged.
pub fn feed_server(dir: &Path) -> FeedServer {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let state = std::sync::Arc::new(std::sync::Mutex::new(FeedState::default()));
    let dir = dir.to_path_buf();
    let shared = std::sync::Arc::clone(&state);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let dir = dir.clone();
            let state = std::sync::Arc::clone(&shared);
            thread::spawn(move || serve_feed_request(stream, &dir, &state));
        }
    });
    FeedServer { port, state }
}

fn serve_feed_request(stream: TcpStream, dir: &Path, state: &std::sync::Mutex<FeedState>) {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    // Skip the headers.
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) if line == "\r\n" || line == "\n" => break,
            Ok(_) => {}
        }
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_owned();
    let (delay, missing, no_length, redirect) = {
        let mut state = state.lock().unwrap();
        state.requests.push(path.clone());
        (
            state.slow.get(&path).copied(),
            state.missing.contains(&path),
            state.no_length.contains(&path),
            state.redirects.get(&path).cloned(),
        )
    };
    if let Some(delay) = delay {
        thread::sleep(delay);
    }
    if let Some(to) = redirect {
        let mut stream = reader.into_inner();
        let _ = stream.write_all(
            format!(
                "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .as_bytes(),
        );
        let _ = stream.flush();
        return;
    }
    let relative = path.trim_start_matches('/');
    let body = if missing || relative.split('/').any(|part| part == "..") {
        None
    } else {
        fs::read(dir.join(relative))
            .ok()
            .filter(|_| dir.join(relative).is_file())
    };
    let mut stream = reader.into_inner();
    let _ = match body {
        Some(body) if no_length => stream
            .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
            .and_then(|()| stream.write_all(&body)),
        Some(body) => stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .as_bytes(),
            )
            .and_then(|()| stream.write_all(&body)),
        None => stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
    let _ = stream.flush();
}

/// A fake release written into a feed folder.
pub struct FakeRelease {
    pub version: String,
    pub archive: PathBuf,
    pub sha256: String,
    pub size: u64,
}

/// Writes `agent-office-<version>-aarch64-apple-darwin.tar.gz` into
/// `<feed>/v<version>/` in the release layout (one `Agent Office.app`, whose
/// `Info.plist` reads `fake app`), then `<feed>/update-feed/prerelease.json`
/// naming it, signed with the test key. The app's `agent-office` is a shell
/// script: `--version` prints the version,
/// `service check` exits `check_exit`, and `service install` appends its
/// argv to `install.log` beside it (and `release service install` to
/// `$AO_FAKE_LAUNCHCTL_LOG` when set, so a test sees it among the
/// `launchctl` calls), appends to `lock.log` beside it whether
/// `$AGENT_OFFICE_HOME/service.lock` was free (`0`) or held, copies its
/// app to `$HOME/Applications/Agent Office.app` when
/// `$AO_FAKE_INSTALL_PLACES` is set, and exits `$AO_FAKE_INSTALL_EXIT` (0
/// when unset). Nothing in it is code-signed.
pub fn fake_release(feed: &Path, version: &str, check_exit: i32) -> FakeRelease {
    use std::os::unix::fs::PermissionsExt;

    let staging = tempfile::tempdir().unwrap();
    let top = staging.path().join(format!("agent-office-{version}"));
    let macos = top.join("Agent Office.app/Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    let binary = macos.join("agent-office");
    fs::write(
        &binary,
        format!(
            "#!/bin/sh\n\
             # A fake agent-office {version} for the update tests.\n\
             case \"$1 ${{2:-}}\" in\n\
             \"--version \") echo \"agent-office {version}\"; exit 0 ;;\n\
             \"service check\") exit {check_exit} ;;\n\
             \"service install\")\n\
               printf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/install.log\"\n\
               if [ -n \"${{AO_FAKE_LAUNCHCTL_LOG:-}}\" ]; then echo 'release service install' >> \"$AO_FAKE_LAUNCHCTL_LOG\"; fi\n\
               lock=\"${{AGENT_OFFICE_HOME:-}}/service.lock\"\n\
               if [ -x /usr/bin/lockf ]; then /usr/bin/lockf -k -s -t 0 \"$lock\" true; else flock -n \"$lock\" true; fi; echo $? >> \"$(dirname \"$0\")/lock.log\"\n\
               if [ -n \"${{AO_FAKE_INSTALL_PLACES:-}}\" ]; then\n\
                 app=$(cd \"$(dirname \"$0\")/../..\" && pwd)\n\
                 mkdir -p \"$HOME/Applications\" && cp -R \"$app\" \"$HOME/Applications/Agent Office.app\"\n\
               fi\n\
               exit \"${{AO_FAKE_INSTALL_EXIT:-0}}\" ;;\n\
             esac\n\
             exit 2\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let menu = macos.join("Agent Office");
    fs::write(&menu, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&menu, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        top.join("Agent Office.app/Contents/Info.plist"),
        "fake app\n",
    )
    .unwrap();

    let asset = agent_office::update::manifest::asset_name(version);
    let tag = format!("v{version}");
    let release_dir = feed.join(&tag);
    fs::create_dir_all(&release_dir).unwrap();
    let archive = release_dir.join(&asset);
    let status = Command::new(agent_office::update::install::TAR)
        .env("COPYFILE_DISABLE", "1")
        .args(["--uid", "0", "--gid", "0", "--numeric-owner", "-czf"])
        .arg(&archive)
        .arg("-C")
        .arg(staging.path())
        .arg(format!("agent-office-{version}"))
        .status()
        .unwrap();
    assert!(status.success(), "tar failed");
    let bytes = fs::read(&archive).unwrap();
    let release = FakeRelease {
        version: version.to_owned(),
        sha256: sha256_hex(&bytes),
        size: bytes.len() as u64,
        archive,
    };
    let manifest = json!({
        "schema": 1,
        "channel": "prerelease",
        "version": version,
        "tag": tag,
        "url": format!("{}{tag}/{asset}", agent_office::update::download_prefix()),
        "asset": asset,
        "sha256": release.sha256,
        "size": release.size,
        "published_ms": 1_765_000_000_000_i64,
    });
    write_signed_manifest(feed, "prerelease", &serde_json::to_vec(&manifest).unwrap());
    release
}

/// Writes `<feed>/update-feed/<channel>.json` holding `bytes`, and its
/// signature by the test key.
pub fn write_signed_manifest(feed: &Path, channel: &str, bytes: &[u8]) {
    let dir = feed.join("update-feed");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{channel}.json")), bytes).unwrap();
    fs::write(
        dir.join(format!("{channel}.json.minisig")),
        sign_with_test_key(bytes),
    )
    .unwrap();
}
