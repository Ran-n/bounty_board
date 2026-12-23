/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.302139
+ Revised: 	2026/12/21 15:42:45.496299
*/

//! The hidden page reader (the Python `test_page_window.py`), the app's side: one window at a time, its answer,
//! its errors and closing. Fake processes.

use super::fakes::{FakeSpawner, Started};
use crate::{PageWindow, ReaderOptions};
use bounty_board_core::log_capture::logs_at;
use bounty_board_official_site::{Browser, BrowserError};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const URL: &str = "https://www.tixr.com/e/200848";

struct Opened {
    window: Arc<PageWindow>,
    _folder: tempfile::TempDir,
    folder: std::path::PathBuf,
}

fn window(spawner: &Arc<FakeSpawner>, wait: Duration) -> Opened {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_owned();
    let window = PageWindow::new(
        Arc::new(|| vec!["app.exe".to_owned(), "read-page".to_owned()]),
        path.join("profile"),
        path.join("logs").join("page-window.log"),
    )
    .with_options(ReaderOptions {
        spawner: Arc::clone(spawner) as _,
        poll: Duration::from_millis(20),
        wait,
        quit: Duration::from_millis(500),
        local_only: false,
    });
    Opened {
        window: Arc::new(window),
        _folder: folder,
        folder: path,
    }
}

fn answers(message: serde_json::Value) -> Arc<FakeSpawner> {
    FakeSpawner::playing(move |child: &Started| {
        child.send(&message);
        child.end(0);
    })
}

fn failed_with(found: Result<String, BrowserError>, part: &str) -> bool {
    matches!(found, Err(BrowserError(ref message)) if message.contains(part))
}

#[test]
fn test_the_page_comes_back() {
    let spawner = answers(json!({"html": "<p>Price $40</p>"}));
    let opened = window(&spawner, Duration::from_secs(5));
    let (found, logged) = logs_at(tracing::Level::INFO, || opened.window.read(URL));
    assert_eq!(found.unwrap(), "<p>Price $40</p>");
    let child = spawner.last();
    assert_eq!(child.args, ["app.exe", "read-page"]);
    assert_eq!(child.config()["url"], URL);
    assert_eq!(
        child.config()["storage"],
        json!(opened.folder.join("profile"))
    );
    assert!(!child.killed());
    assert!(
        logged.contains(&format!("read {URL} in the page window (16 characters)")),
        "{logged}"
    );
}

#[test]
fn test_the_windows_error_comes_back() {
    let opened = window(
        &answers(json!({"error": "not loaded after 30 s"})),
        Duration::from_secs(5),
    );
    assert!(failed_with(
        opened.window.read(URL),
        "not loaded after 30 s"
    ));
}

#[test]
fn test_a_window_that_ends_without_answering_says_so() {
    let opened = window(
        &FakeSpawner::playing(|child| child.end(3)),
        Duration::from_secs(5),
    );
    assert!(failed_with(
        opened.window.read(URL),
        "exit code 3, see page-window.log"
    ));
}

#[test]
fn test_a_window_that_never_answers_is_ended() {
    let spawner = FakeSpawner::idle();
    let opened = window(&spawner, Duration::from_millis(100));
    assert!(failed_with(opened.window.read(URL), "no answer in 0.1 s"));
    assert!(spawner.last().killed());
}

#[test]
fn test_a_window_that_will_not_start() {
    let opened = window(&FakeSpawner::broken("not found"), Duration::from_secs(5));
    assert!(failed_with(
        opened.window.read(URL),
        "could not start the page window: not found"
    ));
    // and the next read tries afresh
    assert!(failed_with(opened.window.read(URL), "not found"));
}

#[test]
fn test_close_ends_the_open_window_and_refuses_more() {
    let spawner = FakeSpawner::idle();
    let opened = window(&spawner, Duration::from_secs(5));
    let reading = Arc::clone(&opened.window);
    let worker = std::thread::spawn(move || reading.read(URL));
    spawner.wait_started(1);
    opened.window.close();
    let found = worker.join().unwrap();
    assert_eq!(found, Err(BrowserError("the app is closing".to_owned())));
    assert!(spawner.last().killed());
    assert!(failed_with(opened.window.read(URL), "closing"));
    assert_eq!(spawner.starts(), 1);
}

#[test]
fn test_close_with_no_window_is_harmless() {
    window(&FakeSpawner::idle(), Duration::from_secs(5))
        .window
        .close();
}

#[test]
fn test_one_window_at_a_time() {
    let release = Arc::new(bounty_board_core::stop::StopSignal::new());
    let (held, count) = (Arc::clone(&release), Arc::new(AtomicUsize::new(0)));
    let spawner = FakeSpawner::playing(move |child| {
        let number = count.fetch_add(1, Ordering::SeqCst) + 1;
        if number == 1 {
            held.wait(Duration::from_secs(5));
        }
        child.send(&json!({"html": format!("page {number}")}));
        child.end(0);
    });
    let opened = window(&spawner, Duration::from_secs(5));
    let results = Arc::new(Mutex::new(Vec::new()));
    let read = |window: &Arc<PageWindow>| {
        let (window, results) = (Arc::clone(window), Arc::clone(&results));
        std::thread::spawn(move || {
            let page = window.read(URL).unwrap();
            results.lock().unwrap().push(page);
        })
    };
    let one = read(&opened.window);
    spawner.wait_started(1);
    let two = read(&opened.window);
    std::thread::sleep(Duration::from_millis(200));
    // the second waits for the first window
    assert!(!two.is_finished() && spawner.starts() == 1);
    release.set();
    one.join().unwrap();
    two.join().unwrap();
    assert_eq!(*results.lock().unwrap(), ["page 1", "page 2"]);
    assert_eq!(spawner.starts(), 2);
}

#[test]
fn unit_the_window_says_where_it_keeps_its_data_and_how_it_starts() {
    let opened = window(&answers(json!({"html": "<p>"})), Duration::from_secs(1));
    assert_eq!(opened.window.storage(), opened.folder.join("profile"));
    assert_eq!(
        opened.window.log_file(),
        opened.folder.join("logs").join("page-window.log")
    );
    assert_eq!(opened.window.command_line(), ["app.exe", "read-page"]);
}
