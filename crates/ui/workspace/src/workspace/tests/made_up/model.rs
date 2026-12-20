/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.184140
+ Revised: 	2026/12/20 11:52:11.850249
*/

//! The made-up model: how the checks go, the log and the licence, changed by the tests between frames.

use crate::{ShellData, Told};
use bounty_board_check::{Activity, CheckLog, Reading};
use bounty_board_core::{
    store::{RunOutcome, RunRecord, StoreError},
    testing::start,
};
use jiff::ToSpan;
use std::sync::{Mutex, MutexGuard, PoisonError};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the made-up model says, changed between frames, and how often it was asked.
pub struct Model {
    pub activity: Activity,
    pub log: Result<CheckLog, StoreError>,
    pub licensed: bool,
    pub checks: usize,
    pub resumed: usize,
    pub reads: usize,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            activity: Activity::default(),
            log: Ok(checked(went_well())),
            licensed: true,
            checks: 0,
            resumed: 0,
            reads: 0,
        }
    }
}

#[derive(Default)]
pub struct FakeData {
    model: Mutex<Model>,
    changed: Mutex<Vec<Told>>,
    licence: Mutex<Vec<Told>>,
}

/// A check that ended a moment ago, and two unread alerts.
pub fn checked(outcome: RunOutcome) -> CheckLog {
    CheckLog {
        last_run: Some(RunRecord {
            id: 1,
            started_at: start() - 5.minutes(),
            finished_at: Some(start()),
            outcome: Some(outcome),
        }),
        unread: 2,
        now: start(),
    }
}

/// Two events and three tournaments found.
pub fn went_well() -> RunOutcome {
    RunOutcome {
        pages_found: 2,
        regionals_found: 3,
        ..RunOutcome::ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Licensed {
    Yes,
    No,
}

impl FakeData {
    pub fn with<R>(&self, change: impl FnOnce(&mut Model) -> R) -> R {
        change(&mut locked(&self.model))
    }

    pub fn is_licensed(&self) -> bool {
        self.with(|model| model.licensed)
    }

    /// Say that the data changed, from a thread of its own, as the scheduler does.
    pub fn tell(&self) {
        let told = locked(&self.changed).clone();
        let telling = std::thread::spawn(move || told.iter().for_each(|told| told()));
        telling.join().expect("telling never fails");
    }

    /// Say that the licence was looked at, and what was found.
    pub fn look_at_licence(&self, found: Licensed) {
        self.with(|model| model.licensed = found == Licensed::Yes);
        let told = locked(&self.licence).clone();
        told.iter().for_each(|told| told());
    }
}

impl ShellData for FakeData {
    fn activity(&self) -> Activity {
        self.with(|model| model.activity.clone())
    }

    fn log(&self) -> Result<CheckLog, StoreError> {
        self.with(|model| {
            model.reads += 1;
            model.log.clone()
        })
    }

    fn check_now(&self) {
        self.with(|model| {
            model.checks += 1;
            model.activity.reading = Reading::Everything;
        });
    }

    fn licensed(&self) -> bool {
        self.is_licensed()
    }

    fn resume(&self) {
        self.with(|model| model.resumed += 1);
    }

    fn on_change(&self, told: Told) {
        locked(&self.changed).push(told);
    }

    fn on_licence(&self, told: Told) {
        locked(&self.licence).push(told);
    }
}
