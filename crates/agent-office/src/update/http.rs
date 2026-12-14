//! Fetching for the update code: a small [`Http`] trait and its real
//! client on `reqwest`.
//!
//! The real client speaks HTTPS only (redirects included, at most 5) and
//! HTTP/1.1 only, checks certificates with the operating system's trust
//! store (rustls with the platform verifier), and takes proxies from the
//! environment or, where a variable is unset, macOS's manual proxy
//! settings. A test feed (test hooks only) is fetched over plain HTTP with
//! no proxy. Every fetch has a byte cap and a time limit, and an error
//! never carries the URL (GitHub's redirects carry signed queries).

use std::fmt;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncWriteExt;

use super::config::UpdateConfig;

/// How many redirects a fetch follows.
pub const MAX_REDIRECTS: usize = 5;

/// Why a fetch failed. Its text is one short line naming the status or the
/// kind of failure, never a URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// The server answered with a status other than 200.
    Status(u16),
    /// The body ran past its cap.
    TooLarge,
    /// The time limit passed.
    Timeout,
    /// The client refused the request before sending it (not HTTPS, say).
    Refused,
    /// A redirect was refused, or there were too many.
    Redirect,
    /// No connection could be made (DNS, TCP, TLS or the proxy).
    Connect,
    /// Reading the response failed.
    Body,
    /// The download couldn't be written to disk.
    Write,
    /// The HTTP client couldn't be set up.
    Setup,
    /// Any other request failure.
    Other,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(code) => write!(f, "HTTP {code}"),
            Self::TooLarge => f.write_str("the response was larger than allowed"),
            Self::Timeout => f.write_str("timed out"),
            Self::Refused => f.write_str("request refused (HTTPS only)"),
            Self::Redirect => f.write_str("redirect refused or too many redirects"),
            Self::Connect => f.write_str("couldn't connect"),
            Self::Body => f.write_str("reading the response failed"),
            Self::Write => f.write_str("couldn't write the download"),
            Self::Setup => f.write_str("the HTTP client couldn't start"),
            Self::Other => f.write_str("the request failed"),
        }
    }
}

impl std::error::Error for HttpError {}

impl HttpError {
    /// Sorts a `reqwest` error by kind, dropping its URL.
    fn from_reqwest(e: reqwest::Error) -> Self {
        let e = e.without_url();
        if e.is_timeout() {
            Self::Timeout
        } else if e.is_redirect() {
            Self::Redirect
        } else if e.is_builder() {
            Self::Refused
        } else if e.is_connect() {
            Self::Connect
        } else if e.is_body() || e.is_decode() {
            Self::Body
        } else if let Some(status) = e.status() {
            Self::Status(status.as_u16())
        } else {
            Self::Other
        }
    }
}

/// What the update code fetches with. Each call has a byte cap and a time
/// limit; any status but 200 is [`HttpError::Status`].
pub trait Http: Send + Sync + 'static {
    /// Fetches `url` into memory: at most `cap` bytes within `limit`.
    fn get(
        &self,
        url: &str,
        cap: u64,
        limit: Duration,
    ) -> impl Future<Output = Result<Vec<u8>, HttpError>> + Send;

    /// Downloads `url` to `to` (created or truncated): at most `cap` bytes
    /// within `limit`. On any failure `to` is removed. Returns the number
    /// of bytes written.
    fn download(
        &self,
        url: &str,
        to: &Path,
        cap: u64,
        limit: Duration,
    ) -> impl Future<Output = Result<u64, HttpError>> + Send;
}

/// The real client.
pub struct ReqwestHttp {
    client: Option<reqwest::Client>,
}

impl ReqwestHttp {
    /// Builds the client `config` calls for: HTTPS only with proxies, or,
    /// for a test feed, plain HTTP allowed with no proxy. A client that
    /// can't be built fails every fetch with [`HttpError::Setup`].
    pub fn new(config: &UpdateConfig) -> Self {
        let mut builder = reqwest::Client::builder()
            .https_only(!config.test_feed())
            .http1_only()
            .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS));
        if config.test_feed() {
            builder = builder.no_proxy();
        }
        let client = match builder.build() {
            Ok(client) => Some(client),
            Err(e) => {
                tracing::error!(error = %HttpError::from_reqwest(e), "update HTTP client failed to start");
                None
            }
        };
        Self { client }
    }

    fn client(&self) -> Result<&reqwest::Client, HttpError> {
        self.client.as_ref().ok_or(HttpError::Setup)
    }
}

/// Sends a GET for `url` and returns the response once its status is 200
/// and its declared length, if any, is within `cap`.
async fn start(
    client: &reqwest::Client,
    url: &str,
    cap: u64,
) -> Result<reqwest::Response, HttpError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(HttpError::from_reqwest)?;
    let status = response.status();
    if status != reqwest::StatusCode::OK {
        return Err(HttpError::Status(status.as_u16()));
    }
    if response.content_length().is_some_and(|len| len > cap) {
        return Err(HttpError::TooLarge);
    }
    Ok(response)
}

/// Reads the next chunk, failing once the total would pass `cap`.
async fn next_chunk(
    response: &mut reqwest::Response,
    read: u64,
    cap: u64,
) -> Result<Option<impl std::ops::Deref<Target = [u8]>>, HttpError> {
    let chunk = response.chunk().await.map_err(HttpError::from_reqwest)?;
    match chunk {
        Some(chunk) if read + chunk.len() as u64 > cap => Err(HttpError::TooLarge),
        other => Ok(other),
    }
}

impl Http for ReqwestHttp {
    async fn get(&self, url: &str, cap: u64, limit: Duration) -> Result<Vec<u8>, HttpError> {
        let client = self.client()?;
        let fetch = async {
            let mut response = start(client, url, cap).await?;
            let mut body = Vec::new();
            while let Some(chunk) = next_chunk(&mut response, body.len() as u64, cap).await? {
                body.extend_from_slice(&chunk);
            }
            Ok(body)
        };
        tokio::time::timeout(limit, fetch)
            .await
            .unwrap_or(Err(HttpError::Timeout))
    }

    async fn download(
        &self,
        url: &str,
        to: &Path,
        cap: u64,
        limit: Duration,
    ) -> Result<u64, HttpError> {
        let client = self.client()?;
        let fetch = async {
            let mut response = start(client, url, cap).await?;
            let mut file = tokio::fs::File::create(to)
                .await
                .map_err(|_| HttpError::Write)?;
            let mut written = 0u64;
            while let Some(chunk) = next_chunk(&mut response, written, cap).await? {
                file.write_all(&chunk).await.map_err(|_| HttpError::Write)?;
                written += chunk.len() as u64;
            }
            file.sync_all().await.map_err(|_| HttpError::Write)?;
            Ok(written)
        };
        let result = tokio::time::timeout(limit, fetch)
            .await
            .unwrap_or(Err(HttpError::Timeout));
        if result.is_err() {
            match tokio::fs::remove_file(to).await {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => tracing::warn!("couldn't remove a failed download"),
            }
        }
        result
    }
}
