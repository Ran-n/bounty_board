/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.550664
+ Revised: 	2026/12/16 03:56:14.414220
*/

//! The real windows, end to end: the window's process (the `web_window` example, as `bounty-board.exe` runs it)
//! started by the app's side, WebView2 driving the local fake TCG+ site on 127.0.0.1 (every request off this
//! computer refused), the windows cloaked unless `BOUNTY_BOARD_SHOW_TEST_WINDOW=1`. No live site is reached.

use crate::child::look::Look;
use crate::sign_in::{AppSignInWindow, Options};
use crate::test_site::{PRICE, RENEWED, SIGNED_IN, TestSite};
use crate::{PageWindow, ReaderOptions};
use bounty_board_entries::SignInWindow;
use bounty_board_official_site::Browser;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

/// One real window at a time: each starts a browser engine.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub(super) fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The window's process the tests start: `target/<profile>/examples/web_window.exe`, built once here when the
/// run built only the tests (`cargo llvm-cov` does), with the same flags the tests were built with.
pub(super) fn window_program() -> String {
    static BUILT: OnceLock<String> = OnceLock::new();
    BUILT.get_or_init(build_window_program).clone()
}

fn build_window_program() -> String {
    let test = std::env::current_exe().expect("the test's own path");
    let profile = test
        .parent()
        .and_then(|deps| deps.parent())
        .expect("the target folder");
    let program = profile
        .join("examples")
        .join(format!("web_window{}", std::env::consts::EXE_SUFFIX));
    if !program.exists() {
        let cargo = std::env::var("CARGO").expect("tests run by cargo");
        let target = profile.parent().expect("the target folder");
        let status = std::process::Command::new(cargo)
            .args([
                "build",
                "-p",
                "bounty-board-sign-in",
                "--example",
                "web_window",
                "--target-dir",
            ])
            .arg(target)
            .status()
            .expect("cargo builds the window's program");
        assert!(status.success(), "the window's program did not build");
    }
    assert!(program.exists(), "{} was not built", program.display());
    program.to_string_lossy().into_owned()
}

pub(super) fn shown() -> bool {
    std::env::var("BOUNTY_BOARD_SHOW_TEST_WINDOW").is_ok_and(|v| v == "1")
}

fn look() -> Look {
    Look {
        title: "Bounty Board – TCG+ sign-in".to_owned(),
        visit_title: "Bounty Board – cancel on TCG+".to_owned(),
        loading: "Loading…".to_owned(),
        close: "Close".to_owned(),
        bg: "#32302f".to_owned(),
        fg: "#ebdbb2".to_owned(),
        dim: "#a89984".to_owned(),
        line: "#504945".to_owned(),
    }
}

fn sign_in_window(folder: &tempfile::TempDir, site: &TestSite) -> (AppSignInWindow, PathBuf) {
    let program = window_program();
    let log = folder.path().join("logs").join("sign-in-window.log");
    let window = AppSignInWindow::new(
        Arc::new(move || vec![program.clone(), crate::child::SIGN_IN.to_owned()]),
        Arc::new(look),
        folder.path().join("profile"),
        log.clone(),
    )
    .with_options(Options {
        poll: Duration::from_millis(50),
        site: Some(site.site()),
        local_only: true,
        cloaked: !shown(),
        tick: Some(Duration::from_millis(150)),
        ..Options::default()
    });
    (window, log)
}

#[test]
fn lifecycle_the_real_window_signs_in_turns_the_banner_down_and_leaves_no_session() {
    let _one = one_at_a_time();
    let (folder, site) = (
        tempfile::tempdir().expect("a scratch folder"),
        TestSite::start(),
    );
    let (window, log) = sign_in_window(&folder, &site);
    assert_eq!(
        window.capture(None).expect("a window"),
        Some(SIGNED_IN.to_owned())
    );
    assert!(
        !site.bodies("/banner-rejected").is_empty(),
        "the cookie banner was turned down"
    );
    assert_eq!(site.bodies("/kept-at-load"), ["null"]);
    // a second window on the same profile: the first-visit choices kept, the session gone
    assert_eq!(
        window.capture(None).expect("a window"),
        Some(SIGNED_IN.to_owned())
    );
    assert_eq!(site.bodies("/kept-at-load"), ["null", "en"]);
    let written = std::fs::read_to_string(&log).expect("the window's log");
    assert!(!written.contains(SIGNED_IN), "the token is never logged");
    released(folder);
}

#[test]
fn lifecycle_the_real_window_visits_signed_in_logs_the_writes_and_brings_back_the_renewed_token() {
    let _one = one_at_a_time();
    let (folder, site) = (
        tempfile::tempdir().expect("a scratch folder"),
        TestSite::start(),
    );
    let (window, log) = sign_in_window(&folder, &site);
    let held = window.visit("visit-token", &site.url("/event/5"), None);
    assert_eq!(held.expect("a window"), Some(RENEWED.to_owned()));
    assert_eq!(site.bodies("/seen-token"), ["visit-token"]);
    assert_eq!(
        site.bodies("/api/user/5/register"),
        ["ANSWER-TO-QUESTIONNAIRE"]
    );
    let written = std::fs::read_to_string(&log).expect("the window's log");
    assert!(
        written.contains("TCG+ site called POST /api/user/5/register: HTTP 200"),
        "{written}"
    );
    for secret in ["SECRET", "ANSWER-TO", "visit-token", RENEWED] {
        assert!(
            !written.contains(secret),
            "{secret} reached the log: {written}"
        );
    }
    released(folder);
}

#[test]
fn lifecycle_the_hidden_reader_reads_a_page_its_scripts_fill_in() {
    let _one = one_at_a_time();
    let (folder, site) = (
        tempfile::tempdir().expect("a scratch folder"),
        TestSite::start(),
    );
    let program = window_program();
    let reader = PageWindow::new(
        Arc::new(move || vec![program.clone(), crate::child::READ_PAGE.to_owned()]),
        folder.path().join("profile"),
        folder.path().join("page-window.log"),
    )
    .with_options(ReaderOptions {
        poll: Duration::from_millis(50),
        local_only: true,
        ..ReaderOptions::default()
    });
    let page = reader.read(&site.url("/shop")).expect("the page");
    assert!(page.contains(PRICE), "{page}");
    released(folder);
}

/// What a window's process wrote to the app, kept in memory.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Written {
    fn lines(&self) -> Vec<serde_json::Value> {
        let bytes = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        String::from_utf8(bytes)
            .expect("UTF-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON line"))
            .collect()
    }
}

/// Runs a window's process main in this process, on a thread of its own (the engine's message loop needs one).
fn run_here(
    main: fn(
        &mut dyn std::io::BufRead,
        &crate::child::Sender,
        &dyn crate::child::view::Engine,
    ) -> i32,
    config: serde_json::Value,
) -> (i32, Vec<serde_json::Value>) {
    let written = Written::default();
    let output = written.clone();
    let code = std::thread::spawn(move || {
        let mut input = std::io::Cursor::new(format!("{config}\n"));
        main(
            &mut input,
            &crate::child::Sender::new(Box::new(output)),
            &crate::engine::WryEngine,
        )
    })
    .join()
    .expect("the window's thread");
    (code, written.lines())
}

#[test]
fn lifecycle_the_engine_signs_in_within_this_process() {
    let _one = one_at_a_time();
    let (folder, site) = (
        tempfile::tempdir().expect("a scratch folder"),
        TestSite::start(),
    );
    let config = serde_json::json!({
        "storage": folder.path().join("profile"), "look": look(), "over": [0, 0, 1200, 900],
        "site": site.site(), "local_only": true, "cloaked": !shown(), "tick_ms": 150,
    });
    let (code, sent) = run_here(crate::child::run_window, config);
    assert_eq!(
        (code, sent),
        (0, vec![serde_json::json!({"token": SIGNED_IN})])
    );
    released(folder);
}

#[test]
fn lifecycle_the_engine_reads_a_hidden_page_within_this_process() {
    let _one = one_at_a_time();
    let (folder, site) = (
        tempfile::tempdir().expect("a scratch folder"),
        TestSite::start(),
    );
    let config = serde_json::json!({
        "storage": folder.path().join("profile"), "url": site.url("/shop"), "local_only": true,
    });
    let (code, sent) = run_here(crate::child::run_reader, config);
    assert_eq!(code, 0);
    let page = sent[0]["html"].as_str().expect("the page");
    assert!(page.contains(PRICE), "{page}");
    released(folder);
}

/// Deletes the scratch folder once the browser engine's processes have let go of the profile in it (they close a
/// moment after their window).
pub(super) fn released(folder: tempfile::TempDir) {
    let path = folder.keep();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while let Err(error) = std::fs::remove_dir_all(&path) {
        assert!(
            std::time::Instant::now() < deadline,
            "the profile is still held: {error}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}
