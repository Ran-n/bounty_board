/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.197116
+ Revised: 	2026/12/20 01:11:23.027086
*/

//! Ported from `tests/adapters/test_settings_writer.py`: the background writer of the settings file. Bursts
//! collapse into one write of the newest state, writes keep their order, a failed write is reported and the next
//! one still goes out, and closing writes what is pending and gives up on a writer that hangs.

use super::disk::{ScriptedDisk, open_on};
use super::json_file::{WAIT, change, scratch};
use crate::preferences::Settings;
use crate::repository::SettingsRepository;
use crate::writer::{OnFailed, SaveError, SettingsWriter, WRITER_THREAD, WriteSettings};
use bounty_board_core::log_capture::logs_at;
use std::{
    io,
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::Duration,
};

/// What a write function was given, and on which thread; it can be held until released, and made to fail.
#[derive(Default)]
struct Recorder {
    written: Mutex<Vec<String>>,
    threads: Mutex<Vec<String>>,
    fail: Mutex<Option<fn() -> SaveError>>,
    gate: (Mutex<bool>, Condvar),
    started: (Mutex<bool>, Condvar),
}

fn wait_for(flag: &(Mutex<bool>, Condvar)) -> bool {
    let guard = flag.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (guard, _) = flag
        .1
        .wait_timeout_while(guard, WAIT, |open| !*open)
        .unwrap_or_else(PoisonError::into_inner);
    *guard
}

fn raise(flag: &(Mutex<bool>, Condvar)) {
    *flag.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
    flag.1.notify_all();
}

impl Recorder {
    /// Writes at once.
    fn open() -> Arc<Self> {
        let recorder = Self::default();
        raise(&recorder.gate);
        Arc::new(recorder)
    }

    /// Holds each write until the gate is raised.
    fn held() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn write(&self, settings: &Settings) -> Result<(), SaveError> {
        let name = thread::current().name().unwrap_or_default().to_owned();
        self.threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name);
        raise(&self.started);
        wait_for(&self.gate);
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(settings.theme.clone());
        match *self.fail.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(fail) => Err(fail()),
            None => Ok(()),
        }
    }

    fn written(&self) -> Vec<String> {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn writer(recorder: &Arc<Recorder>) -> (SettingsWriter, Arc<Mutex<Vec<String>>>) {
    writer_on(recorder, None)
}

/// A writer whose thread, when `refuse` is given, won't start (failing with it).
fn writer_on(
    recorder: &Arc<Recorder>,
    refuse: Option<crate::writer::Spawn>,
) -> (SettingsWriter, Arc<Mutex<Vec<String>>>) {
    let failures: Arc<Mutex<Vec<String>>> = Arc::default();
    let (rec, told) = (Arc::clone(recorder), Arc::clone(&failures));
    let write: WriteSettings = Box::new(move |settings| rec.write(settings));
    let on_failed: OnFailed = Box::new(move |error| {
        let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
        told.push(told_as(error));
    });
    let writer = match refuse {
        Some(spawn) => SettingsWriter::spawned_by(write, on_failed, spawn),
        None => SettingsWriter::new(write, on_failed),
    };
    (writer, failures)
}

/// What a failure listener was told: the error's kind (and the file error's own kind) and its text, so a test
/// checks it got the very error the write failed with.
fn told_as(error: &SaveError) -> String {
    match error {
        SaveError::File(error) => format!("file {:?}: {error}", error.kind()),
        SaveError::Unexpected(text) => format!("unexpected: {text}"),
    }
}

fn themed(theme: &str) -> Arc<Settings> {
    Arc::new(Settings {
        theme: theme.to_owned(),
        ..Settings::default()
    })
}

/// Filter clicks come faster than the disk: the writes that were overtaken are never made.
#[test]
fn test_a_burst_while_a_write_waits_is_one_write_of_the_newest_state() {
    let rec = Recorder::held();
    let (writer, _) = writer(&rec);
    writer.submit(themed("first"));
    assert!(wait_for(&rec.started));
    for theme in ["b1", "b2", "b3", "b4"] {
        writer.submit(themed(theme));
    }
    raise(&rec.gate);
    assert!(writer.flush(WAIT));
    assert_eq!(rec.written(), ["first", "b4"]);
    writer.close(WAIT);
}

#[test]
fn test_writes_keep_the_order_they_were_made_in() {
    let rec = Recorder::open();
    let (writer, _) = writer(&rec);
    for theme in ["a", "b", "c"] {
        writer.submit(themed(theme));
        assert!(writer.flush(WAIT));
    }
    assert_eq!(rec.written(), ["a", "b", "c"]);
    writer.close(WAIT);
}

#[test]
fn test_every_write_happens_on_the_writer_thread() {
    let rec = Recorder::open();
    let (writer, _) = writer(&rec);
    writer.submit(themed("a"));
    assert!(writer.flush(WAIT));
    assert_eq!(
        *rec.threads.lock().unwrap_or_else(PoisonError::into_inner),
        [WRITER_THREAD]
    );
    writer.close(WAIT);
}

#[test]
fn test_a_failed_write_is_reported_and_the_next_one_still_goes_out() {
    let rec = Recorder::open();
    *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = Some(|| {
        SaveError::File(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Access is denied",
        ))
    });
    let (writer, failures) = writer(&rec);
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        writer.submit(themed("a"));
        assert!(writer.flush(WAIT));
    });
    assert_eq!(
        *failures.lock().unwrap_or_else(PoisonError::into_inner),
        ["file PermissionDenied: Access is denied"]
    );
    assert!(logged.contains("could not save the settings"), "{logged}");
    *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = None;
    writer.submit(themed("b"));
    assert!(writer.flush(WAIT));
    assert_eq!(rec.written().len(), 2);
    writer.close(WAIT);
}

/// A bug (a panic, Python's `ValueError`) in the write: reported, and logged with where it was caught.
#[test]
fn test_a_bug_while_writing_is_logged_in_full_and_reported() {
    let rec = Recorder::open();
    *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = Some(|| panic!("not a file error"));
    let (writer, failures) = writer(&rec);
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        writer.submit(themed("a"));
        assert!(writer.flush(WAIT));
    });
    assert_eq!(
        *failures.lock().unwrap_or_else(PoisonError::into_inner),
        ["unexpected: not a file error"]
    );
    let lines: Vec<&str> = logged.lines().collect();
    assert!(
        lines.len() == 1 && lines[0].contains("saving the settings failed: \"not a file error\""),
        "{logged}"
    );
    assert!(
        lines[0].contains("backtrace=Backtrace [{ fn: "),
        "the trace is logged: {logged}"
    );
    writer.close(WAIT);
}

/// The Python writer reset its "busy" mark in a `finally` and caught every exception, so a bug in one write never
/// stopped the next; a panic that killed the Rust thread left every later change unwritten and `flush` waiting.
#[test]
fn regression_a_bug_while_writing_leaves_the_writer_working() {
    let rec = Recorder::open();
    *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = Some(|| panic!("a bug"));
    let (writer, failures) = writer(&rec);
    let ((), _) = logs_at(tracing::Level::ERROR, || {
        writer.submit(themed("a"));
        assert!(writer.flush(WAIT));
        *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = None;
        writer.submit(themed("b"));
        assert!(writer.flush(WAIT));
    });
    assert_eq!(rec.written(), ["a", "b"]);
    assert_eq!(
        *failures.lock().unwrap_or_else(PoisonError::into_inner),
        ["unexpected: a bug"]
    );
    let started = std::time::Instant::now();
    writer.close(WAIT);
    assert!(started.elapsed() < WAIT, "closed at once");
    assert_eq!(rec.written(), ["a", "b"]);
}

/// A failure listener's bug is logged with its trace, and the writer goes on.
#[test]
fn unit_a_failure_listener_that_panics_is_logged_and_the_writer_goes_on() {
    let rec = Recorder::open();
    *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) =
        Some(|| SaveError::Unexpected("not a file error".into()));
    let write: WriteSettings = {
        let rec = Arc::clone(&rec);
        Box::new(move |settings| rec.write(settings))
    };
    let writer = SettingsWriter::new(write, Box::new(|_| panic!("listener bug")));
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        writer.submit(themed("a"));
        assert!(writer.flush(WAIT));
        *rec.fail.lock().unwrap_or_else(PoisonError::into_inner) = None;
        writer.submit(themed("b"));
        assert!(writer.flush(WAIT));
    });
    let lines: Vec<&str> = logged.lines().collect();
    assert!(
        lines.len() == 2
            && lines[0].contains("saving the settings failed: \"not a file error\"")
            && lines[1].contains("telling of a failed save failed: listener bug")
            && lines[1].contains("backtrace=Backtrace ["),
        "{logged}"
    );
    assert_eq!(rec.written(), ["a", "b"]);
    writer.close(WAIT);
}

#[test]
fn test_flush_says_no_when_a_write_is_still_held() {
    let rec = Recorder::held();
    let (writer, _) = writer(&rec);
    writer.submit(themed("a"));
    assert!(wait_for(&rec.started));
    assert!(!writer.flush(Duration::from_millis(10)));
    raise(&rec.gate);
    assert!(writer.flush(WAIT));
    writer.close(WAIT);
}

#[test]
fn test_close_writes_what_is_pending_and_stops_the_thread() {
    let rec = Recorder::held();
    let (writer, _) = writer(&rec);
    writer.submit(themed("a"));
    assert!(wait_for(&rec.started));
    writer.submit(themed("latest"));
    raise(&rec.gate);
    let ((), logged) = logs_at(tracing::Level::ERROR, || writer.close(WAIT));
    assert_eq!(rec.written().last().map(String::as_str), Some("latest"));
    assert!(!logged.contains("did not finish"), "{logged}");
}

#[test]
fn test_a_change_after_close_is_written_on_the_calling_thread() {
    let rec = Recorder::open();
    let (writer, _) = writer(&rec);
    writer.close(WAIT);
    let ((), logged) = logs_at(tracing::Level::WARN, || writer.submit(themed("late")));
    assert_eq!(rec.written(), ["late"]);
    let here = thread::current().name().unwrap_or_default().to_owned();
    assert_eq!(
        *rec.threads.lock().unwrap_or_else(PoisonError::into_inner),
        [here]
    );
    assert!(logged.contains("after the writer closed"), "{logged}");
}

#[test]
fn test_a_writer_that_hangs_at_close_is_logged_not_waited_for() {
    let rec = Recorder::held();
    let (writer, _) = writer(&rec);
    writer.submit(themed("a"));
    assert!(wait_for(&rec.started));
    let ((), logged) = logs_at(tracing::Level::ERROR, || {
        writer.close(Duration::from_millis(50))
    });
    assert!(
        logged.contains("did not finish within 0.05 s: the last change may be lost"),
        "{logged}"
    );
    raise(&rec.gate); // let the stuck thread end so the test leaves no thread behind
    assert!(writer.flush(WAIT));
}

/// The close timeout is logged as Python's `%s` of a float writes it: the default reads "10.0 s", not "10 s".
#[test]
fn unit_the_close_timeout_is_logged_in_python_seconds() {
    let seconds =
        |timeout: Duration| bounty_board_core::python::repr::float_json(timeout.as_secs_f64());
    assert_eq!(seconds(crate::writer::CLOSE_TIMEOUT), "10.0");
    assert_eq!(seconds(Duration::from_millis(50)), "0.05");
    assert_eq!(seconds(Duration::from_millis(1500)), "1.5");
}

/// Used to be: every change wrote the settings file on the caller's thread, the window's event loop for a click,
/// so a slow disk or a virus scan froze the window. The write now happens on the writer's thread.
#[test]
fn regression_settings_are_never_written_on_the_thread_that_changed_them() {
    let (_folder, path) = scratch();
    let disk = ScriptedDisk::busy_for(0);
    let repo = open_on(&path, Arc::clone(&disk));
    change(&repo, &mut |s| s.theme = "nord".to_owned());
    assert!(repo.flush(WAIT));
    repo.close();
    assert_eq!(
        *disk
            .write_threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        [WRITER_THREAD]
    );
}

#[test]
fn unit_with_no_writer_thread_each_change_is_written_by_whoever_makes_it() {
    let rec = Recorder::open();
    let refuse: crate::writer::Spawn = |_, _| Err(io::Error::other("no more threads"));
    let (writer, _) = writer_on(&rec, Some(refuse));
    let here = thread::current().name().unwrap_or_default().to_owned();
    let ((), logged) = logs_at(tracing::Level::WARN, || {
        writer.submit(themed("a"));
        writer.submit(themed("b"));
    });
    assert!(
        logged.contains("no settings writer thread (no more threads)"),
        "{logged}"
    );
    assert_eq!(rec.written(), ["a", "b"]);
    assert_eq!(
        *rec.threads.lock().unwrap_or_else(PoisonError::into_inner),
        [here.clone(), here]
    );
    assert!(writer.flush(WAIT));
    writer.close(WAIT);
}
