/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.490464
+ Revised: 	2026/12/15 20:24:17.490464
*/

//! A channel that records what it sends (Python's `FakeNotifier`), for the main channels and the players' own
//! addresses alike.

use super::locked;
use crate::notify::{Batching, Message, Notifier, NotifyError, PersonalNotifier};
use bounty_board_settings::{Settings, Switch};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Runs before every message is sent, with the address (`None` on the main channel): a test can wait there,
/// fail the message or panic as a buggy notifier would.
pub type Hook = Arc<dyn Fn(Option<&str>, &Message) -> Result<(), NotifyError> + Send + Sync>;

/// A channel that keeps every message it sends; it can be switched off, made to fail, and given a main address.
pub struct FakeNotifier {
    channel: String,
    per_alert: AtomicBool,
    enabled: AtomicBool,
    broken_batching: AtomicBool,
    fail: Mutex<Option<String>>,
    main: Mutex<String>,
    hook: Mutex<Option<Hook>>,
    sent: Mutex<Vec<Message>>,
    sent_to: Mutex<Vec<(String, Message)>>,
}

impl FakeNotifier {
    /// An enabled channel called `channel`, one message per batch.
    pub fn new(channel: &str) -> Self {
        Self {
            channel: channel.to_owned(),
            per_alert: AtomicBool::new(false),
            enabled: AtomicBool::new(true),
            broken_batching: AtomicBool::new(false),
            fail: Mutex::new(None),
            main: Mutex::new(String::new()),
            hook: Mutex::new(None),
            sent: Mutex::new(Vec::new()),
            sent_to: Mutex::new(Vec::new()),
        }
    }

    /// The same channel, sending each alert of a batch as its own message.
    pub fn per_alert(self) -> Self {
        self.set_per_alert(Batching::PerAlert);
        self
    }

    /// The same channel, switched off.
    pub fn disabled(self) -> Self {
        self.enabled.store(false, Ordering::Relaxed);
        self
    }

    /// The same channel, failing every message with `error`.
    pub fn failing(self, error: &str) -> Self {
        self.fail_with(Some(error));
        self
    }

    pub fn set_per_alert(&self, batching: Batching) {
        self.per_alert
            .store(batching == Batching::PerAlert, Ordering::Relaxed);
    }

    pub fn set_enabled(&self, enabled: Switch) {
        self.enabled.store(enabled == Switch::On, Ordering::Relaxed);
    }

    /// Every message from now on fails with `error` (`None`: they go out again).
    pub fn fail_with(&self, error: Option<&str>) {
        *locked(&self.fail) = error.map(str::to_owned);
    }

    /// Where this channel sends every alert while enabled.
    pub fn set_main(&self, address: &str) {
        address.clone_into(&mut locked(&self.main));
    }

    /// Runs `hook` before every message.
    pub fn on_send(&self, hook: Hook) {
        *locked(&self.hook) = Some(hook);
    }

    /// Asking how this channel batches panics from now on (a bug outside the sending of a message).
    pub fn break_batching(&self) {
        self.broken_batching.store(true, Ordering::Relaxed);
    }

    /// The messages sent on the main channel, in order.
    pub fn sent(&self) -> Vec<Message> {
        locked(&self.sent).clone()
    }

    /// The messages sent to players' own addresses, in order.
    pub fn sent_to(&self) -> Vec<(String, Message)> {
        locked(&self.sent_to).clone()
    }

    fn check(&self, address: Option<&str>, message: &Message) -> Result<(), NotifyError> {
        let hook = locked(&self.hook).clone();
        if let Some(hook) = hook {
            hook(address, message)?;
        }
        match locked(&self.fail).clone() {
            Some(error) => Err(NotifyError(error)),
            None => Ok(()),
        }
    }
}

impl Notifier for FakeNotifier {
    fn channel(&self) -> &str {
        &self.channel
    }

    fn batching(&self) -> Batching {
        assert!(
            !self.broken_batching.load(Ordering::Relaxed),
            "{} batching bug",
            self.channel
        );
        if self.per_alert.load(Ordering::Relaxed) {
            Batching::PerAlert
        } else {
            Batching::Together
        }
    }

    fn is_enabled(&self, _settings: &Settings) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    fn send(&self, message: &Message, _settings: &Settings) -> Result<(), NotifyError> {
        self.check(None, message)?;
        locked(&self.sent).push(message.clone());
        Ok(())
    }
}

impl PersonalNotifier for FakeNotifier {
    fn send_to(
        &self,
        address: &str,
        message: &Message,
        _settings: &Settings,
    ) -> Result<(), NotifyError> {
        self.check(Some(address), message)?;
        locked(&self.sent_to).push((address.to_owned(), message.clone()));
        Ok(())
    }

    fn main_address(&self, _settings: &Settings) -> String {
        if self.enabled.load(Ordering::Relaxed) {
            locked(&self.main).clone()
        } else {
            String::new()
        }
    }
}
