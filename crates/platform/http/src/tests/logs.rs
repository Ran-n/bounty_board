/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.968440
+ Revised: 	2026/12/15 12:07:52.968440
*/

//! What a test's code logged, as text, through a subscriber of its own thread.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex, PoisonError},
};

#[derive(Clone)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What `run` returned and every line it logged, debug and up.
pub(super) fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
    let sink = Sink(Arc::default());
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .finish();
    let result = tracing::subscriber::with_default(subscriber, run);
    let text = String::from_utf8(
        sink.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone(),
    )
    .expect("the log is text");
    (result, text)
}

/// The lines of `log` at `level` (`"INFO"`, `"WARN"`, …).
pub(super) fn at(log: &str, level: &str) -> usize {
    log.lines()
        .filter(|line| line.split_whitespace().nth(1) == Some(level))
        .count()
}
