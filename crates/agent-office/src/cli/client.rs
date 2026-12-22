//! A small HTTP/1.1 client for the service's socket.
//!
//! Every request reads the token file afresh, because the service writes a
//! new token on every start. A request, reply included, must finish within
//! 10 s (or the client's own limit, see [`Client::with_timeout`]); the
//! `/events` stream is exempt once its reply head has arrived.

use std::path::{Path, PathBuf};
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::client::conn::http1;
use hyper::header::{CONTENT_TYPE, HOST};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::UnixStream;

use super::CliError;
use crate::paths;
use crate::service::auth::TOKEN_HEADER;

/// The default limit on one request and its reply.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// A request body and its type.
#[derive(Clone)]
struct Body {
    content_type: &'static str,
    bytes: Bytes,
}

pub struct Client {
    socket: PathBuf,
    token_path: PathBuf,
    timeout: Duration,
}

impl Client {
    pub fn new(home: &Path) -> Result<Self, CliError> {
        let socket = paths::socket_path(home).map_err(|e| CliError::Unreachable(e.to_string()))?;
        Ok(Self {
            socket,
            token_path: paths::token_path(home),
            timeout: REQUEST_TIMEOUT,
        })
    }

    /// Sets the limit on each request and its reply (10 s by default).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub async fn get(&self, path: &str) -> Result<Value, CliError> {
        self.call(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value, CliError> {
        self.call(Method::POST, path, Some(body)).await
    }

    /// Posts raw bytes, such as an image; the reply is JSON, sorted as in
    /// [`Self::call`].
    pub async fn post_bytes(&self, path: &str, body: Vec<u8>) -> Result<Value, CliError> {
        let body = Body {
            content_type: "application/octet-stream",
            bytes: body.into(),
        };
        self.exchange(Method::POST, path, Some(body)).await
    }

    /// One JSON request. A 2xx reply is returned; a 4xx is `Refused` and a
    /// 5xx is `Service`, each carrying the service's `{code, detail}`.
    ///
    /// A 401 is retried once with the token read again: the service may
    /// have restarted, with a new token, between the read and the request.
    /// A 401 comes from the auth check, before any route runs, so the
    /// retry never repeats a change.
    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, CliError> {
        let body = body.map(|value| Body {
            content_type: "application/json",
            bytes: value.to_string().into(),
        });
        self.exchange(method, path, body).await
    }

    /// One request, with the 401 retry [`Self::call`] describes.
    async fn exchange(
        &self,
        method: Method,
        path: &str,
        body: Option<Body>,
    ) -> Result<Value, CliError> {
        match self
            .call_once(method.clone(), path, body.clone(), self.timeout)
            .await
        {
            Err(CliError::Refused(v)) if v["code"] == "unauthorized" => {
                self.call_once(method, path, body, self.timeout).await
            }
            result => result,
        }
    }

    /// One `GET /ping` that must finish within `limit`, without the 401
    /// retry: any reply at all shows the service is answering.
    pub async fn ping(&self, limit: Duration) -> Result<Value, CliError> {
        self.call_once(Method::GET, "/ping", None, limit).await
    }

    async fn call_once(
        &self,
        method: Method,
        path: &str,
        body: Option<Body>,
        limit: Duration,
    ) -> Result<Value, CliError> {
        let exchange = async {
            let response = self.send(method, path, body).await?;
            let status = response.status();
            let bytes = response
                .into_body()
                .collect()
                .await
                .map_err(|e| CliError::Unreachable(format!("the reply was cut off: {e}")))?
                .to_bytes();
            classify(status, &bytes)
        };
        // The service may have queued the request before the limit ran
        // out, and a queued request still runs: say so, so a caller retries
        // with care (the same `--client-id` for `answer`, a read before a
        // republish).
        tokio::time::timeout(limit, exchange).await.map_err(|_| {
            CliError::Unreachable(format!(
                "no reply within {} s; the request may still have been applied",
                limit.as_secs_f64()
            ))
        })?
    }

    /// Opens `GET /events?session=<session>` and returns once the reply
    /// head has arrived, so the subscription is live; while it lasts, the
    /// service counts it as a connected wait for `session`. Only the head
    /// is under the request limit. A 401 is retried once with the token
    /// read again, as in [`Self::call`].
    pub async fn events_for(&self, session: &str) -> Result<Events, CliError> {
        let path = format!("/events?session={}", segment(session));
        match self.events_once(&path).await {
            Err(CliError::Refused(v)) if v["code"] == "unauthorized" => {
                self.events_once(&path).await
            }
            result => result,
        }
    }

    async fn events_once(&self, path: &str) -> Result<Events, CliError> {
        let response = tokio::time::timeout(self.timeout, self.send(Method::GET, path, None))
            .await
            .map_err(|_| {
                CliError::Unreachable(format!("no reply within {} s", self.timeout.as_secs_f64()))
            })??;
        let status = response.status();
        if !status.is_success() {
            let bytes = response
                .into_body()
                .collect()
                .await
                .map(|b| b.to_bytes())
                .unwrap_or_default();
            return Err(classify(status, &bytes).err().unwrap_or_else(|| {
                CliError::Service(json!({"code": "unexpected_reply", "status": status.as_u16()}))
            }));
        }
        Ok(Events {
            body: response.into_body(),
            pending: Vec::new(),
        })
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<Body>,
    ) -> Result<Response<Incoming>, CliError> {
        let token = std::fs::read_to_string(&self.token_path)
            .map_err(|e| CliError::Unreachable(format!("the socket token can't be read: {e}")))?;
        let stream = UnixStream::connect(&self.socket)
            .await
            .map_err(|e| CliError::Unreachable(format!("the socket can't be reached: {e}")))?;
        let (mut sender, connection) = http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|e| CliError::Unreachable(e.to_string()))?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(HOST, "localhost")
            .header(TOKEN_HEADER, token.trim());
        let body = match body {
            Some(body) => {
                request = request.header(CONTENT_TYPE, body.content_type);
                Full::new(body.bytes)
            }
            None => Full::new(Bytes::new()),
        };
        let request = request
            .body(body)
            .map_err(|_| CliError::Unreachable("the socket token is malformed".into()))?;
        sender
            .send_request(request)
            .await
            .map_err(|e| CliError::Unreachable(e.to_string()))
    }
}

/// Sorts a reply by status. A body without `{code}` is replaced by one that
/// names the status.
fn classify(status: StatusCode, bytes: &[u8]) -> Result<Value, CliError> {
    let value: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let value = if value.get("code").is_some_and(Value::is_string) {
        value
    } else {
        json!({"code": "unexpected_reply", "status": status.as_u16()})
    };
    if status.is_client_error() {
        Err(CliError::Refused(value))
    } else {
        Err(CliError::Service(value))
    }
}

/// The `/events` stream.
pub struct Events {
    body: Incoming,
    pending: Vec<u8>,
}

impl Events {
    /// The `data` of the next server-sent event, or `None` once the stream
    /// has ended or broken. Comments and frames without data are skipped.
    pub async fn next(&mut self) -> Option<String> {
        loop {
            if let Some(end) = self.pending.windows(2).position(|w| w == b"\n\n") {
                let frame: Vec<u8> = self.pending.drain(..end + 2).collect();
                let text = String::from_utf8_lossy(&frame);
                let data: Vec<&str> = text
                    .lines()
                    .filter_map(|l| l.strip_prefix("data:"))
                    .map(|d| d.strip_prefix(' ').unwrap_or(d))
                    .collect();
                if data.is_empty() {
                    continue;
                }
                return Some(data.join("\n"));
            }
            let frame = self.body.frame().await?.ok()?;
            if let Ok(bytes) = frame.into_data() {
                // Line ends may be CRLF; frames are split on bare LFs.
                self.pending.extend(bytes.iter().filter(|b| **b != b'\r'));
            }
        }
    }
}

/// Percent-encodes one path segment.
pub fn segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
