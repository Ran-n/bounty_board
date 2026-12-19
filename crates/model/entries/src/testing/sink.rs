/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.594124
+ Revised: 	2026/12/16 04:26:14.218760
*/

//! The automatic entries' alert sink in the tests: the real one (the dispatcher) behind a switch that breaks it, as
//! the Python tests broke `dispatcher.dispatch` with a monkeypatch.

use crate::alert_sink::{AlertSink, SinkError};
use bounty_board_alerts::Alert;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Hands every alert to `inner`; `fail` makes each dispatch fail instead, `crash` makes it panic (Python's `1 / 0`).
pub struct BreakableSink {
    inner: Arc<dyn AlertSink>,
    pub fail: AtomicBool,
    pub crash: AtomicBool,
}

impl BreakableSink {
    pub fn new(inner: Arc<dyn AlertSink>) -> Self {
        Self {
            inner,
            fail: AtomicBool::new(false),
            crash: AtomicBool::new(false),
        }
    }
}

impl AlertSink for BreakableSink {
    fn dispatch(&self, alerts: Vec<Alert>) -> Result<(), SinkError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err("division by zero".into());
        }
        assert!(
            !self.crash.load(Ordering::SeqCst),
            "attempt to divide by zero"
        );
        self.inner.dispatch(alerts)
    }
}
