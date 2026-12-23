/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.015450
+ Revised: 	2026/12/21 16:53:02.690726
*/

//! Ported from the cases that apply in `tests/adapters/windows/test_windows.py` and `test_single_instance.py`: one
//! copy holds the lock, a second asks it to show itself, and releasing lets the next one in.

use super::{Instance, acquire, ask_existing_to_show};
use std::{
    io::Write,
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

#[test]
fn test_single_instance_lock_and_show() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (lock, port) = (
        scratch.path().join("instance.lock"),
        scratch.path().join("instance.port"),
    );
    let mut first = acquire(&lock, port.clone())
        .expect("readable")
        .expect("the first copy");
    assert!(
        acquire(&lock, port.clone()).expect("readable").is_none(),
        "a second copy is refused"
    );
    let (shown, heard) = mpsc::channel();
    first
        .listen(move || shown.send(()).expect("the test waits"))
        .expect("listening");
    assert!(
        ask_existing_to_show(&port),
        "the second copy asks the first"
    );
    heard
        .recv_timeout(Duration::from_secs(5))
        .expect("the first copy shows its window");
    first.release();
    let mut next = acquire(&lock, port)
        .expect("readable")
        .expect("the lock is free again");
    next.release();
}

#[test]
fn test_release_deletes_its_own_port_file() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port = scratch.path().join("instance.port");
    let mut first = acquire(&scratch.path().join("instance.lock"), port.clone())
        .expect("readable")
        .expect("first");
    let (shown, heard) = mpsc::channel();
    first
        .listen(move || shown.send(()).expect("the test waits"))
        .expect("listening");
    assert!(ask_existing_to_show(&port));
    heard
        .recv_timeout(Duration::from_secs(5))
        .expect("the first copy was asked to show itself");
    first.release();
    assert!(!port.exists(), "the port file goes with the lock");
}

/// Python's `first` and `second` in `tmp_path`: a running copy, what it hears, and where its port is written.
fn listening(scratch: &tempfile::TempDir) -> (Instance, mpsc::Receiver<()>, PathBuf) {
    let port_path = scratch.path().join("instance.port");
    let mut first = acquire(&scratch.path().join("instance.lock"), port_path.clone())
        .expect("readable")
        .expect("first");
    let (shown, heard) = mpsc::channel();
    first
        .listen(move || shown.send(()).expect("the test waits"))
        .expect("listening");
    (first, heard, port_path)
}

/// A connection to the running copy, at the port it wrote.
fn connect(port_path: &Path) -> TcpStream {
    let port: u16 = std::fs::read_to_string(port_path)
        .expect("written")
        .parse()
        .expect("a port");
    TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connected")
}

#[test]
fn test_unknown_message_is_ignored() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (mut first, heard, port_path) = listening(&scratch);
    connect(&port_path).write_all(b"hello\n").expect("sent");
    assert!(
        heard.recv_timeout(Duration::from_millis(500)).is_err(),
        "not a request to show the window"
    );
    assert!(
        ask_existing_to_show(&port_path),
        "the listener is still there"
    );
    heard
        .recv_timeout(Duration::from_secs(10))
        .expect("the real request is still heard");
    assert!(heard.try_recv().is_err(), "only once");
    first.release();
}

/// A connection that never sent anything used to hold the listener, so a second launch was never shown. The wait
/// is the app's own `READ_TIMEOUT` (Python's test shortened it), so the request is heard after it, not at once.
#[test]
fn regression_a_silent_connection_does_not_block_the_next_launch() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (mut first, heard, port_path) = listening(&scratch);
    let silent = connect(&port_path);
    assert!(ask_existing_to_show(&port_path));
    heard
        .recv_timeout(Duration::from_secs(10))
        .expect("the next launch is heard past the silent connection");
    drop(silent);
    first.release();
}

#[test]
fn regression_release_keeps_a_port_file_that_is_no_longer_its_own() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port_path = scratch.path().join("instance.port");
    let mut first = acquire(&scratch.path().join("instance.lock"), port_path.clone())
        .expect("readable")
        .expect("first");
    first.listen(|| {}).expect("listening");
    std::fs::write(&port_path, "1").expect("another copy's port");
    first.release();
    assert_eq!(std::fs::read_to_string(&port_path).expect("kept"), "1");
}

#[test]
fn test_ask_existing_without_listener_fails_cleanly() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    assert!(!ask_existing_to_show(&scratch.path().join("instance.port")));
}

#[test]
fn test_release_without_its_port_file_is_fine() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port_path = scratch.path().join("instance.port");
    let lock = scratch.path().join("instance.lock");
    let mut first = acquire(&lock, port_path.clone())
        .expect("readable")
        .expect("first");
    first.listen(|| {}).expect("listening");
    std::fs::remove_file(&port_path).expect("someone deleted it");
    first.release();
    assert!(
        acquire(&lock, port_path).expect("readable").is_some(),
        "released all the same"
    );
}

#[test]
fn regression_a_failing_show_does_not_end_the_listener() {
    // A show that failed killed the listener thread while the socket stayed open: later launches showed nothing.
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port = scratch.path().join("instance.port");
    let lock = scratch.path().join("instance.lock");
    let ((), log) = bounty_board_core::log_capture::logs_at(tracing::Level::ERROR, || {
        let mut first = acquire(&lock, port.clone())
            .expect("readable")
            .expect("first");
        let (shown, heard) = mpsc::channel();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        first
            .listen(move || {
                if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    panic!("window gone");
                }
                shown.send(()).expect("the test waits");
            })
            .expect("listening");
        assert!(ask_existing_to_show(&port));
        assert!(ask_existing_to_show(&port));
        heard
            .recv_timeout(Duration::from_secs(10))
            .expect("the second request is still heard");
        first.release();
    });
    // The crash hooks' tests may log a panic of their own meanwhile: only this listener's lines count.
    let failed: Vec<_> = log
        .lines()
        .filter(|line| line.contains("bounty_board::instance: "))
        .collect();
    assert_eq!(failed.len(), 1, "{log}");
    assert!(
        failed[0].contains("ERROR")
            && failed[0].contains("showing the window for a second launch failed")
            && failed[0].contains("window gone"),
        "{log}"
    );
}

#[test]
fn regression_a_start_that_fails_after_the_lock_leaves_nothing_behind() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port = scratch.path().join("instance.port");
    let lock = scratch.path().join("instance.lock");
    let mut first = acquire(&lock, port.clone())
        .expect("readable")
        .expect("first");
    first.listen(|| {}).expect("listening");
    drop(first);
    assert!(!port.exists());
    assert!(acquire(&lock, port).expect("readable").is_some());
}

/// The port file used to stay behind pointing at a dead port, unsaid; one it can't read is said, and the release
/// still finishes (`test_single_instance_robustness.py`).
#[test]
fn regression_release_logs_a_port_file_it_cannot_read_or_delete() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port = scratch.path().join("instance.port");
    let lock = scratch.path().join("instance.lock");
    let mut first = acquire(&lock, port.clone())
        .expect("readable")
        .expect("first");
    first.listen(|| {}).expect("listening");
    // A folder where the file was: it can't be read as one, nor deleted as one.
    std::fs::remove_file(&port).expect("its own file");
    std::fs::create_dir(&port).expect("in its place");
    let ((), log) =
        bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || first.release());
    let warnings: Vec<_> = log.lines().filter(|line| line.contains("WARN")).collect();
    assert_eq!(warnings.len(), 1, "{log}");
    assert!(
        warnings[0].contains("could not remove the port file: "),
        "{log}"
    );
    assert!(port.exists(), "left behind");
    assert!(
        acquire(&lock, port).expect("readable").is_some(),
        "but the release still finished"
    );
}

/// A wake-up that never reached the listener (a security product blocking loopback) left it in `accept`, and the
/// release joined it with no limit: quitting hung before the running mark and the exit line. The failed wake-up is
/// said, the wait ends (Python's `join(timeout=3)`), and the lock still goes.
#[test]
fn regression_a_listener_that_cannot_be_woken_does_not_hang_the_release() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let (mut first, _heard, port_path) = listening(&scratch);
    let closed = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port();
    first.port = Some(closed); // the wake-up goes where nothing listens
    let started = std::time::Instant::now();
    let ((), log) =
        bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || first.release());
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert!(
        log.contains("the second-launch listener could not be woken"),
        "{log}"
    );
    assert!(
        log.contains("the second-launch listener did not stop within 3 s: left behind"),
        "{log}"
    );
    assert!(
        acquire(&scratch.path().join("instance.lock"), port_path.clone())
            .expect("readable")
            .is_some(),
        "the lock went all the same"
    );
    // The listener left behind ends at its next connection.
    drop(connect(&port_path));
}
