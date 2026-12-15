/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.258704
+ Revised: 	2026/12/15 10:34:28.452799
*/

//! A panic on any thread is logged, with its thread and place, before the default handling runs.

use std::{backtrace::Backtrace, panic::PanicHookInfo};

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_panic(info);
        previous(info);
    }));
}

fn log_panic(info: &PanicHookInfo<'_>) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("<unnamed>");
    let location = info
        .location()
        .map(|place| format!("{}:{}:{}", place.file(), place.line(), place.column()));
    let backtrace = backtrace_wanted().then(|| Backtrace::force_capture().to_string());
    tracing::error!(
        target: "bounty_board::panic",
        thread = name,
        location = location.as_deref(),
        backtrace = backtrace.as_deref(),
        "{}",
        panic_message(info)
    );
}

/// The text the panic was raised with, or a fixed phrase when it carries none.
fn panic_message(info: &PanicHookInfo<'_>) -> String {
    info.payload()
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_owned())
}

fn backtrace_wanted() -> bool {
    std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0")
}
