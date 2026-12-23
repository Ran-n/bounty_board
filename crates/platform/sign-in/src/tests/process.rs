/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.475787
+ Revised: 	2026/12/16 03:56:14.339013
*/

//! A window's child process (the Python `test_window_process.py`): starting it with its settings, reading them
//! back there, the one message it answers with (garbage ignored), and ending it. Fake processes, real pipes.

use super::fakes::{FakeSpawner, Lines};
use crate::child::Sender;
use crate::process::{
    Listen, MAX_LOG_BYTES, Outcome, Shared, WindowChild, WindowLog, end, listen, read_messages,
    start,
};
use bounty_board_core::log_capture::logs_at;
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WHAT: &str = "test window";

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().expect("an object")
}

#[test]
fn test_start_hands_the_settings_over_and_logs_to_the_window_file() {
    let folder = tempfile::tempdir().unwrap();
    let spawner = FakeSpawner::idle();
    let log = folder.path().join("logs").join("w.log");
    let command = ["app.exe".to_owned(), "--flag".to_owned()];
    start(
        spawner.as_ref(),
        &command,
        &json!({"storage": "C:/p"}),
        WindowLog::new(&log),
    )
    .unwrap();
    let child = spawner.last();
    assert_eq!(child.args, command);
    assert_eq!(child.config(), json!({"storage": "C:/p"}));
    assert!(log.exists());
}

/// Starts an idle window whose log, `log`, is moved aside from `limit` bytes.
fn start_logging(log: &Path, limit: u64) {
    start(
        FakeSpawner::idle().as_ref(),
        &["app.exe".to_owned()],
        &json!({}),
        WindowLog { path: log, limit },
    )
    .unwrap();
}

/// The window logs were opened for appending and never trimmed, so they grew without end.
#[test]
fn regression_a_full_window_log_is_moved_aside_before_the_next_window() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("w.log");
    std::fs::write(&log, b"old run, long enough").unwrap();
    std::fs::write(folder.path().join("w.log.1"), b"older").unwrap();
    start_logging(&log, 10);
    assert_eq!(
        std::fs::read(folder.path().join("w.log.1")).unwrap(),
        b"old run, long enough"
    );
    assert_eq!(std::fs::read(&log).unwrap(), b"");
    // the window's own start moves it aside at MAX_LOG_BYTES
    let full = vec![b'x'; usize::try_from(MAX_LOG_BYTES).unwrap()];
    std::fs::write(&log, &full).unwrap();
    start_window_logging(&log);
    assert_eq!(std::fs::read(folder.path().join("w.log.1")).unwrap(), full);
    assert_eq!(std::fs::read(&log).unwrap(), b"");
}

/// Starts an idle window as the app does, its log `log` moved aside at [`MAX_LOG_BYTES`].
fn start_window_logging(log: &Path) {
    start(
        FakeSpawner::idle().as_ref(),
        &["app.exe".to_owned()],
        &json!({}),
        WindowLog::new(log),
    )
    .unwrap();
}

#[test]
fn test_a_window_log_under_the_limit_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("w.log");
    std::fs::write(&log, b"short").unwrap();
    start_logging(&log, 100);
    assert_eq!(std::fs::read(&log).unwrap(), b"short");
    assert!(!folder.path().join("w.log.1").exists());
    // one byte under MAX_LOG_BYTES stays where it is when the window starts
    let almost = vec![b'x'; usize::try_from(MAX_LOG_BYTES - 1).unwrap()];
    std::fs::write(&log, &almost).unwrap();
    start_window_logging(&log);
    assert_eq!(std::fs::read(&log).unwrap(), almost);
    assert!(!folder.path().join("w.log.1").exists());
}

#[test]
fn test_a_full_window_log_that_cannot_move_is_appended_to_with_a_warning() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("w.log");
    std::fs::write(&log, b"held open").unwrap();
    // a folder where the old log would go: the move is refused
    std::fs::create_dir(folder.path().join("w.log.1")).unwrap();
    std::fs::write(folder.path().join("w.log.1").join("x"), b"x").unwrap();
    let (_, logged) = logs_at(tracing::Level::WARN, || start_logging(&log, 1));
    assert_eq!(std::fs::read(&log).unwrap(), b"held open");
    assert!(
        logged.contains("could not move the full window log w.log aside"),
        "{logged}"
    );
}

/// Every window's log is moved aside at the same size, the Python app's `MAX_LOG_BYTES`.
#[test]
fn unit_a_window_log_is_moved_aside_from_a_megabyte() {
    let path = Path::new("w.log");
    let log = WindowLog::new(path);
    assert_eq!((log.path, log.limit), (path, 1_000_000));
}

#[test]
fn test_the_settings_are_read_once_and_leave_the_environment() {
    let engine = super::fakes::FakeEngine::default();
    let config = json!({"storage": "C:/p", "url": "https://x"});
    let mut input = io::Cursor::new(format!("{config}\n").into_bytes());
    let lines = Lines::default();
    assert_eq!(
        crate::child::run_reader(&mut input, &Sender::new(Box::new(lines.clone())), &engine),
        0
    );
    // read once: nothing is left for a second read
    assert_eq!(
        crate::child::run_reader(&mut input, &Sender::new(Box::new(lines)), &engine),
        2
    );
    // the settings came on standard input: none of them is in the environment, under any name
    assert!(no_variable_holds("C:/p"));
}

#[test]
fn test_settings_that_are_not_an_object_are_refused() {
    let mut input = io::Cursor::new(b"[1, 2]\n".to_vec());
    let engine = super::fakes::FakeEngine::default();
    let (code, logged) = logs_at(tracing::Level::ERROR, || {
        crate::child::run_reader(
            &mut input,
            &Sender::new(Box::new(Lines::default())),
            &engine,
        )
    });
    assert_eq!(code, 2);
    assert!(
        logged.contains(
            "started without the page window settings (the settings are a list, not an object)"
        ),
        "{logged}"
    );
}

/// The messages a window's output carries, read as the app reads them.
fn read_back(bytes: Vec<u8>, limit: usize) -> Vec<Map<String, Value>> {
    let (send, receive) = mpsc::channel();
    read_messages(io::Cursor::new(bytes), WHAT, limit, &send);
    drop(send);
    receive.into_iter().collect()
}

fn sent_by(message: Value) -> Vec<u8> {
    let lines = Lines::default();
    Sender::new(Box::new(lines.clone())).send(object(message));
    lines.0.lock().unwrap().clone()
}

#[test]
fn test_the_window_reports_back_to_the_app() {
    let found = read_back(sent_by(json!({"token": "tok"})), 1000);
    assert_eq!(found, [object(json!({"token": "tok"}))]);
}

#[test]
fn test_a_big_message_comes_through_whole() {
    let page = format!("<p>{}</p>", "x".repeat(2_000_000));
    let found = read_back(sent_by(json!({"html": page})), 16_000_000);
    assert_eq!(found[0]["html"], page);
}

/// Messages went out escaped as ASCII, so a Japanese page took six bytes a character and could pass the size cap.
#[test]
fn regression_non_latin_text_goes_out_as_utf8_not_escapes() {
    let raw = sent_by(json!({"html": "東京"}));
    assert!(String::from_utf8(raw.clone()).unwrap().contains("東京"));
    assert_eq!(read_back(raw, 1000)[0]["html"], "東京");
}

#[test]
fn test_a_message_over_the_limit_is_ignored_and_named() {
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        read_back(sent_by(json!({"html": "x".repeat(1000)})), 100)
    });
    assert!(found.is_empty());
    assert!(
        logged.contains("ignored a message over 100 bytes from the test window"),
        "{logged}"
    );
}

/// A pipe whose reader is gone.
struct Gone;

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_an_app_that_is_gone_is_logged() {
    let (_, logged) = logs_at(tracing::Level::ERROR, || {
        Sender::new(Box::new(Gone)).send(object(json!({"token": "tok"})));
    });
    assert!(
        logged.contains("could not reach the app") && !logged.contains("tok"),
        "{logged}"
    );
}

/// Runs `listen` on a fake window playing `script`, the window's answers read as the app reads them.
fn listening(
    script: impl Fn(&super::fakes::Started) + Send + Sync + 'static,
    stop: &dyn Fn() -> bool,
) -> Option<Outcome> {
    let folder = log_folder();
    let spawner = FakeSpawner::playing(script);
    let mut child = start(
        spawner.as_ref(),
        &["app".to_owned()],
        &json!({}),
        WindowLog::new(&folder.path().join("w.log")),
    )
    .unwrap();
    let output = child.take_output().unwrap();
    let messages = crate::process::reader(output, WHAT, 1000).unwrap();
    let shared: Shared = Arc::new(Mutex::new(Some(child)));
    let how = Listen {
        poll: Duration::from_millis(20),
        stop,
        what: WHAT,
    };
    listen(&shared, &messages, &how)
}

/// A folder of its own for a test window's log, removed when the test ends.
fn log_folder() -> tempfile::TempDir {
    tempfile::tempdir().expect("a temporary folder")
}

#[test]
fn test_listen_returns_the_message_with_the_secret() {
    // no stranger can reach the window's own pipe; what comes on it that isn't a message is skipped unread
    let script = |child: &super::fakes::Started| {
        child.write(b"[\"planted\"]\n");
        child.write(b"not json\n");
        child.send(&json!({"token": "real"}));
    };
    let (found, logged) = logs_at(tracing::Level::WARN, || listening(script, &|| false));
    assert_eq!(
        found,
        Some(Outcome::Message(object(json!({"token": "real"}))))
    );
    assert!(
        logged.contains("ignored a message from the test window that is a list, not an object"),
        "{logged}"
    );
    assert!(
        logged.contains("unreadable message from the test window") && !logged.contains("planted"),
        "{logged}"
    );
}

#[test]
fn test_listen_returns_the_exit_code_of_a_window_that_ends_first() {
    assert_eq!(
        listening(|child| child.end(3), &|| false),
        Some(Outcome::Exited(3))
    );
}

/// `listen` saw the exit code first and returned it, leaving the answer queued unread.
#[test]
fn regression_an_answer_sent_just_before_the_window_ended_is_not_lost() {
    let script = |child: &super::fakes::Started| {
        child.send(&json!({"token": "renewed"}));
        child.end(0);
    };
    assert_eq!(
        listening(script, &|| false),
        Some(Outcome::Message(object(json!({"token": "renewed"}))))
    );
}

#[test]
fn test_a_window_that_ended_with_only_a_stranger_queued_gives_its_exit_code() {
    let script = |child: &super::fakes::Started| {
        child.write(b"[\"planted\"]\n");
        child.end(4);
    };
    let (found, logged) = logs_at(tracing::Level::WARN, || listening(script, &|| false));
    assert_eq!(found, Some(Outcome::Exited(4)));
    assert!(
        logged.contains("ignored a message from the test window that is a list, not an object")
            && !logged.contains("planted"),
        "{logged}"
    );
}

#[test]
fn test_listen_stops_when_told() {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let told = Arc::clone(&stop);
    let script =
        move |_: &super::fakes::Started| told.store(true, std::sync::atomic::Ordering::SeqCst);
    let stopping = move || stop.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(listening(script, &stopping), None);
}

#[test]
fn test_a_window_ended_while_stopping_is_no_exit_code() {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let told = Arc::clone(&stop);
    let script = move |child: &super::fakes::Started| {
        told.store(true, std::sync::atomic::Ordering::SeqCst);
        child.end(1);
    };
    let stopping = move || stop.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(listening(script, &stopping), None);
}

/// `stop` turning true after the exit was seen (the caller no longer wants the outcome) wins over the code.
#[test]
fn test_a_window_that_ended_while_the_caller_gave_up_gives_nothing() {
    let answers = Mutex::new(vec![true, false]);
    let stopping = move || answers.lock().unwrap().pop().unwrap_or(true);
    assert_eq!(listening(|child| child.end(5), &stopping), None);
}

#[test]
fn test_a_window_that_closes_in_time_is_not_killed() {
    let folder = log_folder();
    let spawner = FakeSpawner::idle();
    let mut child = start(
        spawner.as_ref(),
        &["app".to_owned()],
        &json!({}),
        WindowLog::new(&folder.path().join("w.log")),
    )
    .unwrap();
    spawner.last().end(0);
    end(child.as_mut(), Duration::from_millis(10), WHAT);
    assert!(!spawner.last().killed());
}

#[test]
fn test_a_window_that_will_not_close_is_killed() {
    let folder = log_folder();
    let spawner = FakeSpawner::idle();
    let mut child = start(
        spawner.as_ref(),
        &["app".to_owned()],
        &json!({}),
        WindowLog::new(&folder.path().join("w.log")),
    )
    .unwrap();
    end(child.as_mut(), Duration::from_millis(10), WHAT);
    assert!(spawner.last().killed());
}

/// A child that never ends and can't be ended.
struct Stuck;

impl WindowChild for Stuck {
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }

    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }

    fn poll(&mut self) -> io::Result<Option<i32>> {
        Ok(None)
    }

    fn wait_for(&mut self, _: Duration) -> io::Result<Option<i32>> {
        Ok(None)
    }

    fn kill(&mut self) -> io::Result<()> {
        Err(io::Error::other("access denied"))
    }
}

#[test]
fn test_a_window_that_will_not_end_is_logged() {
    let (_, logged) = logs_at(tracing::Level::ERROR, || {
        end(&mut Stuck, Duration::from_millis(10), "TCG+ sign-in window")
    });
    assert!(
        logged.contains("could not end the TCG+ sign-in window: access denied"),
        "{logged}"
    );
}

#[test]
fn unit_every_kind_of_json_value_is_named() {
    let kinds = [
        (Value::Null, "null"),
        (json!(true), "a boolean"),
        (json!(1), "a number"),
        (json!("x"), "a text"),
        (json!([]), "a list"),
        (json!({}), "an object"),
    ];
    for (value, kind) in kinds {
        assert_eq!(crate::process::json_kind(&value), kind);
    }
}

/// Whether no environment variable's name or value holds `text` (Python passed the settings in one).
pub(super) fn no_variable_holds(text: &str) -> bool {
    std::env::vars_os().all(|(name, value)| {
        !name.to_string_lossy().contains(text) && !value.to_string_lossy().contains(text)
    }) && ["BOUNTY_BOARD_SIGN_IN", "BOUNTY_BOARD_READ_PAGE"]
        .iter()
        .all(|name| std::env::var_os(name).is_none())
}
