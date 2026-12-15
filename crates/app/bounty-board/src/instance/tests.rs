/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.015450
+ Revised: 	2026/12/15 10:34:28.247276
*/

//! Ported from `tests/adapters/windows/test_single_instance.py`'s cases that apply: one copy holds the lock, a
//! second asks it to show itself, and releasing lets the next one in.

use super::{SHOW, acquire, ask_existing_to_show};
use std::{
    io::Write,
    net::{Ipv4Addr, TcpStream},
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

#[test]
fn test_other_messages_and_silent_connections_are_ignored() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port_path = scratch.path().join("instance.port");
    let mut first = acquire(&scratch.path().join("instance.lock"), port_path.clone())
        .expect("readable")
        .expect("first");
    let (shown, heard) = mpsc::channel();
    first
        .listen(move || shown.send(()).expect("the test waits"))
        .expect("listening");
    let port: u16 = std::fs::read_to_string(&port_path)
        .expect("written")
        .parse()
        .expect("a port");
    TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .expect("connected")
        .write_all(b"hello\n")
        .expect("sent");
    let _silent = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connected");
    TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .expect("connected")
        .write_all(SHOW)
        .expect("sent");
    heard
        .recv_timeout(Duration::from_secs(10))
        .expect("the real request is still heard");
    assert!(heard.try_recv().is_err(), "only once");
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
fn test_no_running_copy_to_ask_is_reported() {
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
fn test_a_failing_show_does_not_end_the_listener() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let port = scratch.path().join("instance.port");
    let lock = scratch.path().join("instance.lock");
    let mut first = acquire(&lock, port.clone())
        .expect("readable")
        .expect("first");
    let (shown, heard) = mpsc::channel();
    let calls = std::sync::atomic::AtomicUsize::new(0);
    first
        .listen(move || {
            if calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                panic!("the first show fails");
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
}
