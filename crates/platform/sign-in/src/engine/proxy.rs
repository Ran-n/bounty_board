/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.103534
+ Revised: 	2026/12/16 03:56:13.895604
*/

//! The engine as the work's thread reaches it: each step is posted to the window's thread, which runs it on the web
//! view it owns, and the answer comes back over a channel.

use super::window::WM_TASKS;
use crate::TARGET;
use crate::child::view::{Flags, View};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, PostMessageW};

/// How long a script may take to give its value.
const EVALUATE_WAIT: Duration = Duration::from_secs(10);

/// One step for the web view, run on the window's thread.
pub(crate) type Task = Box<dyn FnOnce(&Host) + Send>;

/// What the window's thread owns: the web view, the steps waiting for it, and the window's signals.
pub(crate) struct Host {
    pub(crate) webview: wry::WebView,
    pub(crate) queue: Receiver<Task>,
    pub(crate) flags: Flags,
}

impl Host {
    /// Runs a script whose value nobody waits for (the title bar on each page).
    pub(crate) fn run_script(&self, script: &str) {
        if let Err(error) = self.webview.evaluate_script(script) {
            tracing::debug!(target: TARGET, "script not run yet: {error}");
        }
    }
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static FLAGS: RefCell<BTreeMap<isize, Flags>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn install(host: Host) {
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
}

/// Drops the web view, on its own thread, once the window is gone.
pub(super) fn uninstall() {
    let host = HOST.with(|slot| slot.borrow_mut().take());
    if let Some(host) = host {
        FLAGS.with(|all| all.borrow_mut().clear());
        drop(host);
    }
}

pub(super) fn set_flags(hwnd: HWND, flags: Flags) {
    FLAGS.with(|all| all.borrow_mut().insert(hwnd as isize, flags));
}

pub(super) fn flags_of(hwnd: HWND) -> Option<Flags> {
    FLAGS.with(|all| all.borrow().get(&(hwnd as isize)).cloned())
}

/// Runs every step waiting for the web view (the window got `WM_TASKS`).
pub(super) fn run_tasks() {
    loop {
        let task = HOST.with(|slot| {
            slot.borrow()
                .as_ref()
                .and_then(|host| host.queue.try_recv().ok())
        });
        let Some(task) = task else {
            return;
        };
        HOST.with(|slot| {
            if let Some(host) = slot.borrow().as_ref() {
                task(host);
            }
        });
    }
}

/// Queues `task` for the window's thread and wakes it; `false` when the window is gone.
pub(super) fn post(hwnd: isize, tasks: &Sender<Task>, task: Task) -> bool {
    if tasks.send(task).is_err() {
        return false;
    }
    // SAFETY: posting to a window that may be gone only fails, which is the answer.
    unsafe { PostMessageW(hwnd as HWND, WM_TASKS, 0, 0) != 0 }
}

/// The work's handle on the engine.
pub struct Proxy {
    hwnd: isize,
    tasks: Mutex<Sender<Task>>,
}

impl Proxy {
    pub(crate) fn new(hwnd: isize, tasks: Sender<Task>) -> Self {
        Self {
            hwnd,
            tasks: Mutex::new(tasks),
        }
    }

    fn post(&self, task: Task) -> bool {
        let tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        post(self.hwnd, &tasks, task)
    }
}

/// The value a script gave, or `Null` while it can't run (pages throw while navigating; the caller's next tick
/// tries again): no answer in time, or one that isn't JSON, is logged.
pub(crate) fn script_value(answer: Result<String, RecvTimeoutError>) -> Value {
    let text = match answer {
        Ok(text) => text,
        Err(error) => {
            tracing::debug!(target: TARGET, "script not run yet: {error}");
            return Value::Null;
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::debug!(target: TARGET, "script not run yet: its value is not JSON ({error})");
        Value::Null
    })
}

/// Deletes every cookie of the web view's profile; a failure is logged.
fn delete_cookies(webview: &wry::WebView) {
    let cookies = match webview.cookies() {
        Ok(cookies) => cookies,
        Err(error) => {
            tracing::error!(target: TARGET, "could not read the cookies of the window's profile: {error}");
            return;
        }
    };
    for cookie in &cookies {
        if let Err(error) = webview.delete_cookie(cookie) {
            tracing::error!(target: TARGET, "could not delete a cookie of the window's profile: {error}");
        }
    }
}

impl View for Proxy {
    fn evaluate(&self, script: &str) -> Value {
        let (answer, answered) = mpsc::channel::<String>();
        let script = script.to_owned();
        let posted = self.post(Box::new(move |host| {
            let reply = answer.clone();
            let ran = host
                .webview
                .evaluate_script_with_callback(&script, move |value| {
                    // the work may have stopped waiting: nobody to tell then
                    let _told = reply.send(value);
                });
            if let Err(error) = ran {
                tracing::debug!(target: TARGET, "script not run yet: {error}");
            }
        }));
        if !posted {
            tracing::debug!(target: TARGET, "script not run yet: the window is gone");
            return Value::Null;
        }
        script_value(answered.recv_timeout(EVALUATE_WAIT))
    }

    fn clear_cookies(&self) {
        let (done, finished) = mpsc::channel::<()>();
        let posted = self.post(Box::new(move |host| {
            delete_cookies(&host.webview);
            // the work may have stopped waiting: nobody to tell then
            let _told = done.send(());
        }));
        if !posted {
            tracing::warn!(target: TARGET, "the window's cookies were not cleared: the window is gone");
        } else if finished.recv_timeout(EVALUATE_WAIT).is_err() {
            tracing::error!(target: TARGET, "the window's cookies were not cleared in time");
        }
    }

    fn load_url(&self, url: &str) {
        let url = url.to_owned();
        let posted = self.post(Box::new(move |host| {
            if let Err(error) = host.webview.load_url(&url) {
                tracing::error!(target: TARGET, "could not open a page in the window: {error}");
            }
        }));
        if !posted {
            tracing::warn!(target: TARGET, "no page opened in the window: the window is gone");
        }
    }

    fn destroy(&self) {
        let hwnd = self.hwnd;
        let posted = self.post(Box::new(move |host| {
            host.flags.asked.set();
            // SAFETY: the window belongs to this thread, which runs the step.
            if unsafe { DestroyWindow(hwnd as HWND) } == 0 {
                let error = std::io::Error::last_os_error();
                tracing::error!(target: TARGET, "could not close the window: {error}");
            }
        }));
        if !posted {
            tracing::warn!(target: TARGET, "the window was not closed: it is gone already");
        }
    }
}
