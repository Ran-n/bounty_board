/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.525132
+ Revised: 	2026/12/22 16:06:06.055384
*/

//! The browser engine in this process, on what only a real window gets: a message the page sends that the window
//! doesn't know, Windows' own close (Alt+F4, the taskbar), a work that panics, and a page address it refuses.

use super::real_windows::{one_at_a_time, released, shown};
use crate::child::view::{Engine, EngineError, Flags, Showing, View, WindowSpec, Work};
use crate::engine::WryEngine;
use bounty_board_core::log_capture::logs_at;
use bounty_board_entries::Area;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

const TITLE: &str = "Bounty Board engine test";

/// A small frameless page that sends the window a message it doesn't know as it loads.
fn bogus_page(storage: PathBuf) -> WindowSpec {
    WindowSpec {
        title: TITLE.to_owned(),
        html: Some("<p>hi</p><script>window.ipc.postMessage('bogus')</script>".to_owned()),
        url: None,
        area: Area::new(0, 0, 400, 300),
        frameless: true,
        showing: if shown() {
            Showing::Shown
        } else {
            Showing::Cloaked
        },
        background: "#32302f".to_owned(),
        storage,
        on_load: None,
        local_only: true,
    }
}

/// Waits for the page to load; a page that hasn't loaded within 20 s fails the test there.
fn loaded(view: &dyn View) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while view.evaluate("document.readyState") != "complete" {
        assert!(
            Instant::now() < deadline,
            "the page did not load within 20 s"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The WARN lines logged while it listens, as they are logged, for a work to wait on.
#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

impl Warnings {
    /// Waits up to 20 s until a warning holding `text` was logged; whether one was.
    fn wait_for(&self, text: &str) -> bool {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if self
                .0
                .lock()
                .unwrap()
                .iter()
                .any(|line| line.contains(text))
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

/// An event's message, as it was written.
struct Message<'a>(&'a mut String);

impl Visit for Message<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            *self.0 = format!("{value:?}");
        }
    }
}

impl<S: tracing::Subscriber> Layer<S> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        if *event.metadata().level() <= tracing::Level::WARN {
            let mut text = String::new();
            event.record(&mut Message(&mut text));
            self.0.lock().unwrap().push(text);
        }
    }
}

/// Runs the window on a thread of its own, as the child's main thread does; what it ended with, and its log.
fn run_window(spec: &WindowSpec, flags: &Flags, work: Work) -> (Result<(), EngineError>, String) {
    logs_at(tracing::Level::WARN, || {
        let logging = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    tracing::dispatcher::with_default(&logging, || {
                        WryEngine.start(spec, flags, work)
                    })
                })
                .join()
                .expect("the window's thread")
        })
    })
}

#[test]
fn lifecycle_a_message_the_window_does_not_know_is_logged_and_passed_over() {
    const UNKNOWN: &str = "the page sent an unknown message (5 characters)";
    let _one = one_at_a_time();
    // The shared subscribers `logs_at` keeps alive, so this test's own one is never passed over (log_capture).
    logs_at(tracing::Level::ERROR, || ());
    let folder = tempfile::tempdir().expect("a scratch folder");
    let warnings = Warnings::default();
    let seen = warnings.clone();
    // The window stays until its message was handled, however long the engine takes to deliver it.
    let work: Work = Box::new(move |view| {
        loaded(view);
        let logged = seen.wait_for(UNKNOWN);
        view.destroy();
        assert!(logged, "the page's message was not handled within 20 s");
    });
    let spec = bogus_page(folder.path().join("profile"));
    let subscriber = tracing_subscriber::registry().with(warnings.clone());
    let started = tracing::subscriber::with_default(subscriber, || {
        let logging = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    tracing::dispatcher::with_default(&logging, || {
                        WryEngine.start(&spec, &Flags::default(), work)
                    })
                })
                .join()
                .expect("the window's thread")
        })
    });
    started.expect("the window");
    let logged = warnings.0.lock().unwrap().clone();
    assert!(logged.iter().any(|line| line == UNKNOWN), "{logged:?}");
    assert!(
        !logged.iter().any(|line| line.contains("panic")),
        "the work ended well: {logged:?}"
    );
    released(folder);
}

#[test]
fn lifecycle_windows_own_close_is_refused_once_then_closes() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        loaded(view);
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        // SAFETY: a NUL-terminated title; the window found is this test's, posted to and never touched.
        unsafe {
            let window = FindWindowW(std::ptr::null(), title.as_ptr());
            assert!(!window.is_null(), "the test window");
            // the first only asks (the work would clear the session); the second closes
            PostMessageW(window, WM_CLOSE, 0, 0);
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
    });
    let flags = Flags::default();
    let (started, _) = run_window(&bogus_page(folder.path().join("profile")), &flags, work);
    started.expect("the window");
    assert!(flags.closed.is_set() && flags.asked.is_set());
    released(folder);
}

#[test]
fn lifecycle_a_work_that_panics_is_logged_as_such() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        view.destroy();
        panic!("a bug in the work");
    });
    let (started, logged) = run_window(
        &bogus_page(folder.path().join("profile")),
        &Flags::default(),
        work,
    );
    started.expect("the window");
    assert!(
        logged.contains("the window's work ended with a panic"),
        "{logged}"
    );
    released(folder);
}

#[test]
fn lifecycle_a_page_address_the_engine_refuses_is_logged() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let work: Work = Box::new(|view| {
        loaded(view);
        view.load_url("not an address");
        // closed twice at once: the second finds the window gone
        view.destroy();
        view.destroy();
    });
    let flags = Flags::default();
    let (started, logged) = run_window(&bogus_page(folder.path().join("profile")), &flags, work);
    started.expect("the window");
    assert!(
        logged.contains("could not open a page in the window"),
        "{logged}"
    );
    assert!(!logged.contains("panic"), "the page loaded: {logged}");
    assert!(flags.closed.is_set());
    released(folder);
}
