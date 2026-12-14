//! The real update HTTP client against the local feed server: its HTTPS
//! rule, byte caps and time limits. Nothing here leaves `127.0.0.1`.

mod common;

use std::fs;
use std::time::Duration;

use agent_office::update::config::UpdateConfig;
use agent_office::update::http::{Http, HttpError, ReqwestHttp};
use common::feed_server;

/// A config for the test feed at `url`, with test hooks on, and any more
/// variables in `more`.
fn hooked(url: &str, more: &[(&str, &str)]) -> UpdateConfig {
    let mut vars: Vec<(String, String)> = vec![("AGENT_OFFICE_TEST_FEED_URL".into(), url.into())];
    vars.extend(more.iter().map(|(k, v)| ((*k).into(), (*v).into())));
    UpdateConfig::from_vars(
        |k| {
            vars.iter()
                .find(|(name, _)| name == k)
                .map(|(_, v)| v.clone())
        },
        true,
    )
}

#[tokio::test]
async fn http_client_refuses_plain_http() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file"), "hello").unwrap();
    let server = feed_server(dir.path());
    let config = UpdateConfig::from_vars(|_| None, false);
    let http = ReqwestHttp::new(&config);
    let fetched = http
        .get(&format!("{}file", server.url()), 1024, config.fetch_limit)
        .await;
    assert_eq!(fetched, Err(HttpError::Refused));
    let to = dir.path().join("download");
    let downloaded = http
        .download(
            &format!("{}file", server.url()),
            &to,
            1024,
            config.fetch_limit,
        )
        .await;
    assert!(downloaded.is_err());
    assert!(!to.exists());
    assert!(server.requests().is_empty());

    // The test feed's client fetches the same file.
    let config = hooked(&server.url(), &[]);
    let http = ReqwestHttp::new(&config);
    let fetched = http
        .get(&format!("{}file", server.url()), 1024, config.fetch_limit)
        .await;
    assert_eq!(fetched, Ok(b"hello".to_vec()));
}

#[tokio::test]
async fn http_get_stops_past_cap() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("body"), vec![b'x'; 101]).unwrap();
    fs::write(dir.path().join("streamed"), vec![b'x'; 101]).unwrap();
    let server = feed_server(dir.path());
    server.no_length("/streamed");
    let config = hooked(&server.url(), &[]);
    let http = ReqwestHttp::new(&config);
    for name in ["body", "streamed"] {
        let url = format!("{}{name}", server.url());
        assert_eq!(
            http.get(&url, 100, config.fetch_limit).await,
            Err(HttpError::TooLarge),
            "{name}"
        );
        assert_eq!(
            http.get(&url, 101, config.fetch_limit)
                .await
                .map(|b| b.len()),
            Ok(101),
            "{name}"
        );
    }
    // Any status but 200 is an error naming it.
    assert_eq!(
        http.get(&format!("{}nothing", server.url()), 100, config.fetch_limit)
            .await,
        Err(HttpError::Status(404))
    );
}

#[tokio::test]
async fn http_download_stops_past_cap_and_removes_file() {
    let dir = tempfile::tempdir().unwrap();
    let served = dir.path().join("served");
    fs::create_dir(&served).unwrap();
    fs::write(served.join("archive"), vec![b'x'; 1001]).unwrap();
    fs::write(served.join("streamed"), vec![b'x'; 1001]).unwrap();
    let server = feed_server(&served);
    server.no_length("/streamed");
    let config = hooked(&server.url(), &[]);
    let http = ReqwestHttp::new(&config);
    let to = dir.path().join("download");
    for name in ["archive", "streamed"] {
        let url = format!("{}{name}", server.url());
        assert_eq!(
            http.download(&url, &to, 1000, config.download_limit).await,
            Err(HttpError::TooLarge),
            "{name}"
        );
        assert!(!to.exists(), "{name} left a file");
        assert_eq!(
            http.download(&url, &to, 1001, config.download_limit).await,
            Ok(1001),
            "{name}"
        );
        assert_eq!(fs::read(&to).unwrap().len(), 1001);
        fs::remove_file(&to).unwrap();
    }
}

#[tokio::test]
async fn http_follows_at_most_five_redirects() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file"), "here").unwrap();
    let server = feed_server(dir.path());
    // Five hops reach the file; six are refused.
    for hop in 0..4 {
        server.redirect(&format!("/five{hop}"), &format!("/five{}", hop + 1));
    }
    server.redirect("/five4", "/file");
    for hop in 0..5 {
        server.redirect(&format!("/six{hop}"), &format!("/six{}", hop + 1));
    }
    server.redirect("/six5", "/file");
    let config = hooked(&server.url(), &[]);
    let http = ReqwestHttp::new(&config);
    assert_eq!(
        http.get(&format!("{}five0", server.url()), 1024, config.fetch_limit)
            .await,
        Ok(b"here".to_vec())
    );
    let refused = http
        .get(&format!("{}six0", server.url()), 1024, config.fetch_limit)
        .await;
    assert_eq!(refused, Err(HttpError::Redirect));
    assert!(!refused.unwrap_err().to_string().contains("://"));
    // Only the five-hop chain reached the file.
    assert_eq!(
        server.requests().iter().filter(|p| *p == "/file").count(),
        1
    );
}

#[tokio::test]
async fn http_times_out() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("slow"), "late").unwrap();
    let server = feed_server(dir.path());
    server.slow("/slow", Duration::from_secs(3));
    let config = hooked(
        &server.url(),
        &[
            ("AGENT_OFFICE_UPDATE_FETCH_MS", "200"),
            ("AGENT_OFFICE_UPDATE_DOWNLOAD_MS", "200"),
        ],
    );
    assert_eq!(config.fetch_limit, Duration::from_millis(200));
    let http = ReqwestHttp::new(&config);
    let url = format!("{}slow", server.url());
    let started = std::time::Instant::now();
    assert_eq!(
        http.get(&url, 1024, config.fetch_limit).await,
        Err(HttpError::Timeout)
    );
    let to = dir.path().join("download");
    assert_eq!(
        http.download(&url, &to, 1024, config.download_limit).await,
        Err(HttpError::Timeout)
    );
    assert!(!to.exists());
    assert!(started.elapsed() < Duration::from_secs(3));
}
