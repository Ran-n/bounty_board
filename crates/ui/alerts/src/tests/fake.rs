/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:46:38.925075
+ Revised: 	2026/12/21 01:46:38.925075
*/

//! The notification log and the channels, in memory.

use super::made_up::record;
use crate::AlertsData;
use bounty_board_alerts::{
    AlertKind, Delivery, DispatchResult, NotificationRecord, delivery_words::PlayerNames,
};
use bounty_board_core::{stop::StopSignal, store::StoreError, testing::start};
use bounty_board_players::PlayerError;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How a test send goes.
#[derive(Clone, Debug)]
pub enum Sending {
    /// Every channel took it: the always-on one the demo has, called `test`.
    Delivered,
    /// No channel is on.
    Nowhere,
    /// The `fake` channel refused it.
    Refused(&'static str),
    /// The log could not be written.
    Broken,
}

/// The notification log and the channels, in memory; a call on the thread the window runs on fails the test.
pub struct FakeAlerts {
    records: Mutex<Vec<NotificationRecord>>,
    names: Mutex<PlayerNames>,
    sending: Mutex<Sending>,
    /// What the channels were given, by title.
    pub sent: Mutex<Vec<String>>,
    /// While set, every call waits until it is cleared (up to 20 s).
    pub hold: Mutex<Option<StopSignal>>,
    broken: Mutex<bool>,
    window: thread::ThreadId,
}

impl FakeAlerts {
    pub(super) fn new(records: Vec<NotificationRecord>) -> Self {
        Self {
            records: Mutex::new(records),
            names: Mutex::default(),
            sending: Mutex::new(Sending::Delivered),
            sent: Mutex::default(),
            hold: Mutex::default(),
            broken: Mutex::new(false),
            window: thread::current().id(),
        }
    }

    pub fn returns(&self, records: Vec<NotificationRecord>) {
        *locked(&self.records) = records;
    }

    pub fn names(&self, names: &[(i64, &str)]) {
        let named = names.iter().map(|(id, name)| (*id, (*name).to_owned()));
        *locked(&self.names) = named.collect();
    }

    pub fn sends(&self, sending: Sending) {
        *locked(&self.sending) = sending;
    }

    /// Every read and write fails from now on, as a locked database would.
    pub fn break_down(&self) {
        *locked(&self.broken) = true;
    }

    pub fn unread(&self) -> usize {
        locked(&self.records)
            .iter()
            .filter(|record| !record.read)
            .count()
    }

    /// Holds every call until [`FakeAlerts::release`].
    pub fn hold(&self) -> StopSignal {
        let hold = StopSignal::new();
        *locked(&self.hold) = Some(hold.clone());
        hold
    }

    pub fn release(&self) {
        if let Some(hold) = locked(&self.hold).take() {
            hold.set();
        }
    }

    fn called(&self) -> Result<(), StoreError> {
        assert_ne!(
            thread::current().id(),
            self.window,
            "called on the UI thread"
        );
        let hold = locked(&self.hold).clone();
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(20));
        }
        if *locked(&self.broken) {
            return Err(StoreError::Failed("database is locked".to_owned()));
        }
        Ok(())
    }

    /// Logs the test as the dispatcher does, the newest first, with how each channel took it.
    fn log_test(&self, deliveries: Vec<Delivery>) {
        let mut records = locked(&self.records);
        let id = records.iter().map(|record| record.id).max().unwrap_or(0) + 1;
        let mut test = record(id, AlertKind::Test, "Test notification");
        test.created_at = start();
        test.deliveries = deliveries;
        records.insert(0, test);
    }
}

impl AlertsData for FakeAlerts {
    fn notifications(&self) -> Result<Vec<NotificationRecord>, StoreError> {
        self.called()?;
        Ok(locked(&self.records).clone())
    }

    fn player_names(&self) -> Result<PlayerNames, PlayerError> {
        self.called()?;
        Ok(locked(&self.names).clone())
    }

    fn mark_all_read(&self) -> Result<i64, StoreError> {
        self.called()?;
        let mut records = locked(&self.records);
        let unread = records.iter_mut().filter(|record| !record.read);
        let mut count = 0;
        for record in unread {
            record.read = true;
            count += 1;
        }
        Ok(count)
    }

    fn send_test(&self) -> Result<DispatchResult, StoreError> {
        self.called()?;
        let deliveries = match locked(&self.sending).clone() {
            Sending::Delivered => vec![Delivery::sent("test")],
            Sending::Nowhere => Vec::new(),
            Sending::Refused(why) => vec![Delivery::failed("fake", why)],
            Sending::Broken => return Err(StoreError::Failed("database is locked".to_owned())),
        };
        if deliveries.iter().any(|delivery| delivery.ok) {
            locked(&self.sent).push("Test notification".to_owned());
        }
        self.log_test(deliveries.clone());
        Ok(DispatchResult {
            notification_ids: Vec::new(),
            deliveries,
        })
    }
}
