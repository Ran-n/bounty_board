/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:12.841103
+ Revised: 	2026/12/22 16:02:36.943740
*/

//! The licence under test: the real one, on the model's in-memory Clavren, held back or broken as a test needs.

use crate::{LicenceData, Services, Told};
use bounty_board_licence::{
    Licence, LicenceCheckFailed, LicenceStatus, LicenceStoreError, testing::LicenceWorld,
};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How the server's answers come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Answers {
    #[default]
    AtOnce,
    /// Not before they are let through.
    Held,
    /// The app itself fails.
    Panic,
}

/// A licence and the world it is in.
pub struct MadeUp {
    pub world: LicenceWorld,
    pub licence: Licence,
    answers: Mutex<Answers>,
    let_through: Condvar,
    told: Mutex<Vec<Told>>,
}

impl MadeUp {
    /// The app's first start on this computer: no licence yet.
    pub fn new() -> Arc<Self> {
        Self::on(LicenceWorld::new())
    }

    pub fn on(world: LicenceWorld) -> Arc<Self> {
        Arc::new(Self {
            licence: world.licence(),
            world,
            answers: Mutex::default(),
            let_through: Condvar::new(),
            told: Mutex::default(),
        })
    }

    pub fn services(self: &Arc<Self>) -> Services {
        Services { data: self.clone() }
    }

    pub fn answer(&self, how: Answers) {
        *locked(&self.answers) = how;
        self.let_through.notify_all();
    }

    /// The daily check found something else, and says so on a thread of its own.
    pub fn tell(&self) {
        let told = locked(&self.told).clone();
        let telling = std::thread::spawn(move || told.iter().for_each(|told| told()));
        telling.join().expect("telling never fails");
    }

    /// Waits as the server makes the app wait.
    fn wait(&self) {
        let answers = locked(&self.answers);
        let answers = self
            .let_through
            .wait_while(answers, |how| *how == Answers::Held)
            .unwrap_or_else(PoisonError::into_inner);
        let how = *answers;
        drop(answers);
        assert!(how != Answers::Panic, "division by zero");
    }
}

impl LicenceData for MadeUp {
    fn status(&self) -> LicenceStatus {
        self.licence.status()
    }

    fn activate(&self, typed_key: &str) -> Result<LicenceStatus, LicenceStoreError> {
        self.wait();
        self.licence.activate(typed_key)
    }

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed> {
        self.wait();
        self.licence.check()
    }

    fn on_change(&self, told: Told) {
        locked(&self.told).push(told);
    }

    fn apply_page(&self) -> Option<String> {
        Some(crate::apply_page(&self.licence))
    }
}
