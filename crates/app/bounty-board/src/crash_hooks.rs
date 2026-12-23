/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.382924
+ Revised: 	2026/12/21 14:48:09.247194
*/

//! Crash hooks (`bootstrap/crash_hooks.py`): a panic on any thread, which would otherwise only reach an error output
//! nobody reads (a release build has no console), is logged on `bounty_board::crash` with its thread, place and
//! backtrace, then handed to the hook that was there before, so nothing changes but that it is seen.
//!
//! [`install`] sets the hook once, however often it is called; [`uninstall`] puts the one before it back. Python's
//! other hooks have nothing to catch here: an error in a destructor is a panic too (this hook logs it), and a gpui
//! task that fails panics on its thread as well.

use std::{
    backtrace::Backtrace,
    panic::PanicHookInfo,
    sync::{Arc, Mutex, PoisonError},
};

const TARGET: &str = "bounty_board::crash";

/// A panic hook, as `std::panic` keeps it.
type Hook = Box<dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static>;

/// The hook that was there before [`install`], while ours is set.
static ORIGINAL: Mutex<Option<Arc<Hook>>> = Mutex::new(None);

/// Log every panic before the hook there was runs. A second call keeps the first one's original.
pub fn install() {
    let mut original = ORIGINAL.lock().unwrap_or_else(PoisonError::into_inner);
    if original.is_some() {
        return;
    }
    let previous: Arc<Hook> = Arc::new(std::panic::take_hook());
    *original = Some(previous.clone());
    std::panic::set_hook(Box::new(move |info| {
        log_panic(info);
        previous(info);
    }));
}

/// Put back the hook [`install`] found; without an install, nothing changes.
pub fn uninstall() {
    let mut original = ORIGINAL.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(previous) = original.take() else {
        return;
    };
    drop(std::panic::take_hook());
    std::panic::set_hook(Box::new(move |info| previous(info)));
}

/// Whether [`install`]'s hook is set.
pub fn installed() -> bool {
    ORIGINAL
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

fn log_panic(info: &PanicHookInfo<'_>) {
    let thread = std::thread::current();
    let place = info.location().map_or_else(
        || "an unknown place".to_owned(),
        |place| format!("{}:{}:{}", place.file(), place.line(), place.column()),
    );
    let backtrace = Backtrace::force_capture();
    let message = panic_message(info);
    match thread.name() {
        Some("main") => {
            tracing::error!(target: TARGET, "uncaught exception: {message} at {place}\n{backtrace}");
        }
        name => {
            let name = name.unwrap_or("<unnamed>");
            tracing::error!(target: TARGET, "uncaught exception in thread {name}: {message} at {place}\n{backtrace}");
        }
    }
}

/// The text the panic was raised with, or a fixed phrase when it carries none.
fn panic_message(info: &PanicHookInfo<'_>) -> String {
    info.payload()
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

#[cfg(test)]
mod tests;
