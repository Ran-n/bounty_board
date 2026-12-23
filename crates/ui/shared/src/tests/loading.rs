/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.391145
+ Revised: 	2026/12/20 11:59:39.471477
*/

//! The ported cases of `tests/ui/test_loader.py`.

use super::{Blank, told, until, window};
use crate::{
    loader::{LOAD_THREAD, Loader},
    messages::Kind,
};
use bounty_board_core::log_capture::logs_at;
use gpui::{Context, TestAppContext};
use std::{
    cell::RefCell,
    convert::Infallible,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
};
use tracing::Level;

type Shown = Rc<RefCell<Vec<i32>>>;

/// What a read was asked with, and the name of its thread.
type Read = (i32, Option<String>);

/// A loader whose reads, recorded, wait for the test to let each go and give back what they were asked with.
struct Held {
    loader: Loader<Blank, i32, i32>,
    reads: Arc<Mutex<Vec<Read>>>,
    shown: Shown,
    go: mpsc::Sender<()>,
}

impl Held {
    fn new() -> Self {
        let (go, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let reads: Arc<Mutex<Vec<_>>> = Arc::default();
        let shown = Shown::default();
        let (read, put) = (Arc::clone(&reads), Rc::clone(&shown));
        let load = move |asked| {
            let name = thread::current().name().map(str::to_owned);
            read.lock().expect("the reads").push((asked, name));
            let wait = wait.lock().expect("one at a time");
            wait.recv().expect("let go");
            Ok::<_, Infallible>(asked)
        };
        let show = move |_: &mut Blank, read, _: &mut Context<Blank>| put.borrow_mut().push(read);
        Self {
            loader: Loader::new("things", load, show),
            reads,
            shown,
            go,
        }
    }

    fn asked(&self) -> Vec<i32> {
        let reads = self.reads.lock().expect("the reads");
        reads.iter().map(|(asked, _)| *asked).collect()
    }

    /// Let so many reads end.
    fn go(&self, reads: usize) {
        for _ in 0..reads {
            self.go.send(()).expect("it reads");
        }
    }
}

#[gpui::test]
fn test_a_request_is_read_and_shown(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let held = Held::new();
    assert!(!held.loader.loaded());
    held.go(1);
    view.update(cx, |_, cx| held.loader.request(1, cx));
    until(cx, "the read", |_| held.loader.loaded());
    assert_eq!((held.asked(), held.shown.take()), (vec![1], vec![1]));
}

/// Three asks while one read runs: that read's result is older than the asks, so it is dropped, and the newest is
/// read once more.
#[gpui::test]
fn test_asks_made_during_a_read_coalesce_into_one_more_read(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let held = Held::new();
    for asked in [1, 2, 3] {
        view.update(cx, |_, cx| held.loader.request(asked, cx));
    }
    until(cx, "the first read", |_| !held.asked().is_empty());
    assert_eq!(held.asked(), [1], "no second read while one is under way");
    held.go(2);
    until(cx, "the second read", |_| held.loader.loaded());
    assert_eq!((held.asked(), held.shown.take()), (vec![1, 3], vec![3]));
}

#[gpui::test]
fn test_a_read_is_never_started_twice_at_once(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let held = Held::new();
    view.update(cx, |_, cx| held.loader.request(1, cx));
    view.update(cx, |_, cx| held.loader.request(2, cx));
    until(cx, "the first read", |_| !held.asked().is_empty());
    let reads = held.reads.lock().expect("the reads").clone();
    assert_eq!(reads, [(1, Some(LOAD_THREAD.to_owned()))]);
    held.go(2);
    until(cx, "the second read", |_| held.loader.loaded());
}

/// The handler only asks: nothing is read before it returns.
#[gpui::test]
fn unit_a_result_shows_on_the_view_and_a_later_request_keeps_it_meanwhile(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let held = Held::new();
    held.go(1);
    view.update(cx, |_, cx| held.loader.request(1, cx));
    until(cx, "the read", |_| held.loader.loaded());
    view.update(cx, |_, cx| held.loader.request(2, cx));
    until(cx, "the second read", |_| held.asked().len() == 2);
    assert!(held.loader.loaded(), "what was shown stays");
    assert_eq!(*held.shown.borrow(), [1]);
    held.go(1);
    until(cx, "what it read", |_| *held.shown.borrow() == [1, 2]);
}

/// What a repository's error is like: what it was doing, caused by the system's error.
#[derive(Debug)]
struct Unread(std::io::Error);

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no list")
    }
}

impl std::error::Error for Unread {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// A failed read used to leave the list empty with no word: it is logged in full, told in words of ours, and what
/// was on screen stays.
#[gpui::test]
fn regression_a_failed_read_is_logged_and_told_in_words(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let shown = Shown::default();
    let put = Rc::clone(&shown);
    let load = |(): ()| Err::<i32, _>(Unread(std::io::Error::other("database is locked")));
    let show = move |_: &mut Blank, read, _: &mut Context<Blank>| put.borrow_mut().push(read);
    let loader = Loader::new("things", load, show);
    let ((), log) = logs_at(Level::ERROR, || {
        view.update(cx, |_, cx| loader.request((), cx));
        until(cx, "the message", |cx| !told(cx).is_empty());
    });
    assert!(!loader.loaded() && shown.borrow().is_empty());
    let words = bounty_board_i18n::t("failure.bug");
    assert_eq!(told(cx), [(Kind::Failure, words)]);
    assert!(
        log.contains("ERROR") && log.contains("reading things failed: no list: database is locked"),
        "in full, its cause included: {log}"
    );
}
