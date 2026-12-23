/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:50:02.351901
+ Revised: 	2026/12/15 13:52:12.391427
*/

//! What a piece of code logs, for the tests that check what it logged (or that it logged nothing), in this
//! crate and the crates above it (feature `test-support`).
//!
//! tracing-core caches per call site whether anyone listens, and while at most one subscriber is alive it works
//! that out from the thread's own subscriber without a lock: a thread with none, registering a call site at
//! that moment, could store "nobody listens" over the answer of a test whose subscriber had just started, and
//! that test then logged nothing. Two subscribers kept alive for good (listening to nothing) make tracing-core
//! always take the lock, so every answer counts every live subscriber.

use std::{
    io,
    sync::{Arc, Mutex, OnceLock},
};
use tracing::{Dispatch, subscriber::NoSubscriber};
use tracing_subscriber::fmt::MakeWriter;

/// Where the captured lines go.
#[derive(Clone, Default)]
pub(crate) struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Buffer {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// What `run` returns, and every ERROR line it logged on this thread.
pub fn logs<T>(run: impl FnOnce() -> T) -> (T, String) {
    logs_at(tracing::Level::ERROR, run)
}

/// What `run` returns, and every line at `level` or above it logged on this thread and the threads it started
/// (they log to the subscriber of the thread that started them).
pub fn logs_at<T>(level: tracing::Level, run: impl FnOnce() -> T) -> (T, String) {
    keep_two_subscribers_alive();
    let buffer = Buffer::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(buffer.clone())
        .with_max_level(level)
        .with_ansi(false)
        .finish();
    let value = tracing::subscriber::with_default(subscriber, run);
    let bytes = buffer
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    (value, String::from_utf8_lossy(&bytes).into_owned())
}

/// Two subscribers that listen to nothing, alive for the whole test run (see the module's note).
fn keep_two_subscribers_alive() {
    static KEPT: OnceLock<[Dispatch; 2]> = OnceLock::new();
    KEPT.get_or_init(|| {
        [
            Dispatch::new(NoSubscriber::default()),
            Dispatch::new(NoSubscriber::default()),
        ]
    });
}
