//! Notifications against a real service, with the fake helper from
//! `tests/fixtures/fake-notifier.sh` in place of the real one (through the
//! `AGENT_OFFICE_NOTIFIER` test hook). No real notification is posted.
//!
//! The notifier handles changes one round at a time, in order, so a test
//! that needs to know earlier changes were handled publishes a sentinel
//! page and waits for its notification. Update notices come from a local
//! feed server with the test key, never the real feed.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::{
    FeedServer, SESSION, Service, env_refs, fake_release, feed_server, short_tmp, update_envs,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-notifier.sh"
);
const WAIT: Duration = Duration::from_secs(15);

/// A service whose notifier is the fake, recording into `<tmp>/posts`.
struct Rig {
    svc: Service,
    tmp: TempDir,
}

impl Rig {
    fn new(extra: &[(&str, &str)]) -> Self {
        Self::with_notifier(Some(FAKE), extra)
    }

    fn with_notifier(notifier: Option<&str>, extra: &[(&str, &str)]) -> Self {
        Self::prepared(notifier, extra, |_| {})
    }

    /// A rig whose home `prepare` sets up before the service starts.
    fn prepared(
        notifier: Option<&str>,
        extra: &[(&str, &str)],
        prepare: impl FnOnce(&Path),
    ) -> Self {
        let tmp = short_tmp();
        let record = tmp.path().join("posts");
        let record = record.to_str().unwrap().to_owned();
        let mut envs: Vec<(&str, &str)> =
            vec![("AGENT_OFFICE_TEST_HOOKS", "1"), ("AO_NOTIFY_LOG", &record)];
        if let Some(program) = notifier {
            envs.push(("AGENT_OFFICE_NOTIFIER", program));
        }
        envs.extend_from_slice(extra);
        let mut svc = Service::new(&envs);
        prepare(&svc.home);
        svc.launch();
        Self { svc, tmp }
    }

    fn record(&self) -> PathBuf {
        self.tmp.path().join("posts")
    }

    /// Every argv the fake helper was given, in order.
    fn posts(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.record())
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .collect()
    }

    /// The update notices posted, in order.
    fn update_posts(&self) -> Vec<Vec<String>> {
        self.posts()
            .into_iter()
            .filter(|p| p[0] == "post-update")
            .collect()
    }

    fn posts_for(&self, page: &str) -> usize {
        self.posts().iter().filter(|p| p[1] == page).count()
    }

    /// Waits until `page` has been posted `n` times.
    fn wait_posts_for(&self, page: &str, n: usize) {
        wait_for(&format!("{n} posts for {page}"), || {
            self.posts_for(page) >= n
        });
    }

    /// Publishes an options page (a question, so it waits on you).
    fn publish(&self, id: &str, title: &str) {
        let reply = self.svc.post(
            "/pages",
            &json!({"id": id, "page_type": "options", "title": title,
                    "data": fixture("options"), "session": SESSION,
                    "folder": "/work/project", "records_dir": "/work/config"}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    /// Publishes `id` and waits for its notification, so every change
    /// before it has been handled.
    fn sentinel(&self, id: &str) {
        self.publish(id, "Sentinel");
        self.wait_posts_for(id, 1);
    }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// The `data` of one of M1's page fixtures.
fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../ao-core/tests/fixtures/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = fs::read_to_string(path).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["data"].clone()
}

#[test]
fn notifies_once_when_page_enters_waiting() {
    let rig = Rig::new(&[]);
    rig.publish("q", "Pick a secret source");
    for n in 0..2 {
        let reply = rig
            .svc
            .patch("/pages/q/state", &json!({"status": format!("Reading {n}")}));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
    rig.wait_posts_for("q", 1);
    // Patch again after the first post, then let a sentinel through.
    let reply = rig
        .svc
        .patch("/pages/q/state", &json!({"status": "Reading again"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    rig.sentinel("s");

    let posts = rig.posts();
    assert_eq!(rig.posts_for("q"), 1, "{posts:?}");
    assert!(posts.contains(&vec![
        "post".to_owned(),
        "q".to_owned(),
        "Pick a secret source".to_owned()
    ]));
    assert!(!rig.svc.log().contains("Pick a secret source"));
}

#[test]
fn no_notification_for_pages_waiting_at_start() {
    let mut rig = Rig::new(&[]);
    rig.publish("q", "Already waiting");
    rig.wait_posts_for("q", 1);

    rig.svc.restart();
    rig.sentinel("s");
    assert_eq!(rig.posts_for("q"), 1, "{:?}", rig.posts());
}

#[test]
fn notifies_again_after_page_leaves_and_reenters() {
    let rig = Rig::new(&[]);
    rig.publish("q", "Pick a secret source");
    rig.wait_posts_for("q", 1);

    // A person answers: the page leaves Waiting on You.
    let cookie = rig.svc.pair_browser();
    let reply = rig.svc.browser(
        "POST",
        "/api/pages/q/answers",
        Some(&cookie),
        &json!({"version": 1, "kind": "answer", "client_id": "c1",
                "data": {"answers": {"secrets": "library", "order": "after"}}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    // So the notifier has seen it leave before the new version.
    rig.sentinel("s1");
    assert_eq!(rig.posts_for("q"), 1);

    // Its agent publishes a new version: it enters again.
    rig.publish("q", "Pick a secret source");
    rig.wait_posts_for("q", 2);
    rig.sentinel("s2");
    assert_eq!(rig.posts_for("q"), 2, "{:?}", rig.posts());
}

#[test]
fn notifies_when_the_rewritten_page_is_published() {
    let rig = Rig::new(&[]);
    rig.publish("q", "Pick a secret source");
    rig.wait_posts_for("q", 1);

    // Its agent starts a rewrite: the page leaves Waiting on You.
    let reply = rig.svc.patch("/pages/q/state", &json!({"rewriting": true}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    // So the notifier has seen it leave before the new version.
    rig.sentinel("s1");
    assert_eq!(rig.posts_for("q"), 1);

    // The next version enters it again.
    rig.publish("q", "Pick a secret source");
    rig.wait_posts_for("q", 2);
    rig.sentinel("s2");
    assert_eq!(rig.posts_for("q"), 2, "{:?}", rig.posts());
}

#[test]
fn notification_title_is_cut_to_120_chars() {
    // The store allows at most 200 characters; the cut counts characters,
    // not bytes, so some take two bytes.
    let title: String = "Ab é? ".chars().cycle().take(200).collect();
    // The helper reports notifications switched off (exit 3).
    let rig = Rig::new(&[("AO_NOTIFY_EXIT", "3")]);
    rig.publish("long", &title);
    rig.wait_posts_for("long", 1);

    let posts = rig.posts();
    let body = &posts[0][2];
    assert_eq!(body.chars().count(), 120);
    assert_eq!(*body, title.chars().take(120).collect::<String>());

    // Its exit code is logged with the page id, and never the title.
    wait_for("the helper's exit code in the log", || {
        rig.svc
            .log()
            .lines()
            .any(|l| l.contains("page=long") && l.contains("code=3"))
    });
    let start: String = title.chars().take(20).collect();
    assert!(!rig.svc.log().contains(&start));
}

#[test]
fn notification_title_passed_as_one_argument() {
    let title = r#"x"; touch pwned; ""#;
    let rig = Rig::new(&[]);
    rig.publish("shell", title);
    rig.wait_posts_for("shell", 1);

    assert_eq!(
        rig.posts(),
        [vec![
            "post".to_owned(),
            "shell".to_owned(),
            title.to_owned()
        ]]
    );
    // The service runs in the test's working folder.
    assert!(!Path::new("pwned").exists());
    assert!(!rig.tmp.path().join("pwned").exists());
    assert!(!rig.svc.home.join("pwned").exists());
}

#[test]
fn missing_notifier_posts_nothing_and_warns_once() {
    let rig = Rig::with_notifier(None, &[]);
    // The notifier logs each page that enters, by id; the second page
    // comes after the first was handled.
    let handled = |id: &str| {
        let needle = format!("page={id}");
        wait_for(&format!("{id} to be handled"), || {
            rig.svc
                .log()
                .lines()
                .any(|l| l.contains("entered") && l.contains(&needle))
        });
    };
    rig.publish("q1", "First");
    handled("q1");
    rig.publish("q2", "Second");
    handled("q2");
    let log = rig.svc.log();
    let warnings: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("WARN") && l.contains("notifications are off"))
        .collect();
    assert_eq!(warnings.len(), 1, "{log}");
    assert!(!rig.record().exists(), "nothing was posted");
    assert!(!log.contains("First") && !log.contains("Second"));
}

// ---- Update notices ----

/// The release the feed offers.
const NEW: &str = "0.1.1-pre.2";

/// A feed offering [`NEW`], and a service on it whose first check runs at
/// once, with `extra`.
fn feed_rig(extra: &[(&str, &str)]) -> (TempDir, FeedServer, Rig) {
    let feed = short_tmp();
    fake_release(feed.path(), NEW, 0);
    let server = feed_server(feed.path());
    let mut more = vec![("AGENT_OFFICE_UPDATE_FIRST_CHECK_MS", "100")];
    more.extend_from_slice(extra);
    let envs = update_envs(&server, &more);
    let rig = Rig::new(&env_refs(&envs));
    (feed, server, rig)
}

/// How many times the feed served the channel's manifest.
fn manifest_fetches(server: &FeedServer) -> usize {
    server
        .requests()
        .iter()
        .filter(|p| p.as_str() == "/update-feed/prerelease.json")
        .count()
}

fn available_notice() -> Vec<String> {
    vec![
        "post-update".to_owned(),
        "Update available".to_owned(),
        format!("Agent Office {NEW} is out. Run agent-office update to install it."),
    ]
}

#[test]
fn update_notification_passed_as_arguments() {
    let (_feed, _server, rig) = feed_rig(&[]);
    wait_for("an update notice", || !rig.update_posts().is_empty());
    assert_eq!(rig.posts(), [available_notice()]);
    // The log names the notice and the version, never its text.
    let log = rig.svc.log();
    assert!(
        log.lines().any(|l| l.contains("posting an update notice")
            && l.contains(r#"notice="available""#)
            && l.contains(NEW)),
        "{log}"
    );
    assert!(!log.contains("is out"), "{log}");
}

#[test]
fn update_notification_once_per_version() {
    let (_feed, server, rig) = feed_rig(&[("AGENT_OFFICE_UPDATE_CHECK_MS", "200")]);
    // Each timed check posts (or not) before the next one fetches, so a
    // third fetch means two checks have found the version and been handled.
    wait_for("three checks", || manifest_fetches(&server) >= 3);
    assert_eq!(rig.update_posts(), [available_notice()]);
    let notified: Option<String> = common::db(&rig.svc.home)
        .query_row(
            "SELECT notified_version FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(notified.as_deref(), Some(NEW));
}

#[test]
fn auto_install_notifies_after_restart() {
    let version = agent_office::version::VERSION;
    let rig = Rig::prepared(Some(FAKE), &[], |home| {
        fs::create_dir_all(home).unwrap();
        let state = json!({"from": "0.1.0", "to": version, "started_ms": 5, "auto": true});
        fs::write(home.join("update-state.json"), state.to_string()).unwrap();
    });
    wait_for("the after-install notice", || {
        !rig.update_posts().is_empty()
    });
    assert_eq!(
        rig.posts(),
        [vec![
            "post-update".to_owned(),
            "Agent Office updated".to_owned(),
            version.to_owned(),
        ]]
    );
}

#[test]
fn auto_not_applied_sets_aside_and_notifies() {
    // The feed offers a version that an automatic install put in place,
    // but the start after it still runs this build.
    const MISSED: &str = "9.9.9";
    let feed = short_tmp();
    fake_release(feed.path(), MISSED, 0);
    let server = feed_server(feed.path());
    let envs = update_envs(&server, &[]);
    let rig = Rig::prepared(Some(FAKE), &env_refs(&envs), |home| {
        fs::create_dir_all(home).unwrap();
        let state = json!({"from": "0.1.0", "to": MISSED, "started_ms": 5, "auto": true});
        fs::write(home.join("update-state.json"), state.to_string()).unwrap();
    });
    wait_for("the failure notice", || !rig.update_posts().is_empty());
    let version = agent_office::version::VERSION;
    assert_eq!(
        rig.posts(),
        [vec![
            "post-update".to_owned(),
            "Update didn't take".to_owned(),
            format!(
                "{MISSED} couldn't be installed; still on {version}. Run agent-office update --to {MISSED} to try again."
            ),
        ]]
    );
    let (last_install, skipped): (String, String) = common::db(&rig.svc.home)
        .query_row(
            "SELECT last_install_json, skipped_json FROM update_state WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let last_install: Value = serde_json::from_str(&last_install).unwrap();
    assert_eq!(last_install["outcome"], "not_applied");
    let skipped: Value = serde_json::from_str(&skipped).unwrap();
    assert_eq!(skipped, json!([MISSED]));

    // Set aside: the feed still names it, but it isn't on offer, so no
    // automatic install would try it again.
    let reply = rig.svc.post("/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body["latest"]["version"], MISSED);
    assert_eq!(reply.body["available"], false);
}

#[test]
fn reverted_asked_install_sets_aside_and_notifies() {
    // An install the owner asked for didn't start, and the start guard put
    // this build back: it sets the version aside and posts one notice.
    const MISSED: &str = "9.9.9";
    let feed = short_tmp();
    fake_release(feed.path(), MISSED, 0);
    let server = feed_server(feed.path());
    let envs = update_envs(&server, &[]);
    let version = agent_office::version::VERSION;
    let rig = Rig::prepared(Some(FAKE), &env_refs(&envs), |home| {
        fs::create_dir_all(home).unwrap();
        let state = json!({"from": version, "to": MISSED, "started_ms": 5, "auto": false,
                           "from_schema": 9, "starts": 1, "reverted": {"reason": "io"}});
        fs::write(home.join("update-state.json"), state.to_string()).unwrap();
    });
    wait_for("the revert notice", || !rig.update_posts().is_empty());
    // Published and handled after the notice's start, so nothing else is on
    // its way.
    rig.sentinel("after");
    assert_eq!(
        rig.update_posts(),
        [vec![
            "post-update".to_owned(),
            "Update didn't take".to_owned(),
            format!(
                "Update to {MISSED} didn't start, so {version} is back. It won't be installed again automatically; run agent-office update --to {MISSED} to try it again."
            ),
        ]]
    );
    let (last_install, skipped): (String, String) = common::db(&rig.svc.home)
        .query_row(
            "SELECT last_install_json, skipped_json FROM update_state WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let last_install: Value = serde_json::from_str(&last_install).unwrap();
    assert_eq!(last_install["outcome"], "not_applied");
    let skipped: Value = serde_json::from_str(&skipped).unwrap();
    assert_eq!(skipped, json!([MISSED]));
}
