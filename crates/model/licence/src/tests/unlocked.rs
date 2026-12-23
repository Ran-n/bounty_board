/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.277527
+ Revised: 	2026/12/22 20:18:13.277527
*/

//! A check or an activation saves the licence with the state unlocked: the window's [`Licence::status`], read every
//! frame, answers while the file is being written, and a time it saw meanwhile still counts once the new state is in.

use crate::licence::{Licence, LicencePorts};
use crate::ports::{LicenceStore, LicenceStoreError};
use crate::status::LicenceKind;
use crate::testing::{KEY, LicenceWorld, MemoryLicenceStore, licence_config};
use bounty_board_core::Clock;
use jiff::ToSpan;
use std::sync::{
    Arc, Mutex,
    mpsc::{Receiver, Sender, channel},
};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

/// The memory store, whose next save, once armed, says it began and waits to be let through.
#[derive(Default)]
struct SlowStore {
    saved: MemoryLicenceStore,
    next: Mutex<Option<(Sender<()>, Receiver<()>)>>,
}

impl SlowStore {
    /// The next save waits: `began` hears when it starts, and it ends when `through` is sent to.
    fn arm(&self) -> (Receiver<()>, Sender<()>) {
        let (began, began_heard) = channel();
        let (through, through_heard) = channel();
        *self.next.lock().expect("armed") = Some((began, through_heard));
        (began_heard, through)
    }
}

impl LicenceStore for SlowStore {
    fn load(&self) -> Result<Option<Vec<u8>>, LicenceStoreError> {
        self.saved.load()
    }

    fn save(&self, data: &[u8]) -> Result<(), LicenceStoreError> {
        let armed = self.next.lock().expect("armed").take();
        if let Some((began, through)) = armed {
            began.send(()).expect("the test hears");
            through.recv_timeout(WAIT).expect("let through");
        }
        self.saved.save(data)
    }
}

#[test]
fn regression_status_answers_while_a_check_writes_the_licence() {
    let world = LicenceWorld::new();
    let store = Arc::new(SlowStore::default());
    let ports = LicencePorts {
        store: store.clone(),
        ..world.ports()
    };
    let licence = Arc::new(Licence::new(licence_config(), ports));
    licence.activate(KEY).expect("activates");
    let (began, through) = store.arm();
    let checking = {
        let licence = Arc::clone(&licence);
        std::thread::spawn(move || licence.check())
    };
    began.recv_timeout(WAIT).expect("the check saves");
    world.clock.advance(1.hour());
    let seen = world.clock.now();
    let (answered, answer) = channel();
    let reading = {
        let licence = Arc::clone(&licence);
        std::thread::spawn(move || answered.send(licence.status().kind))
    };
    let kind = answer.recv_timeout(WAIT);
    through.send(()).expect("the save goes on");
    assert_eq!(
        kind,
        Ok(LicenceKind::Licensed),
        "answered while the file was written"
    );
    reading.join().expect("read").expect("sent");
    let checked = checking.join().expect("checked").expect("an answer");
    assert!(checked.licensed(), "{checked:?}");
    assert_eq!(
        licence.lock().state.latest_seen,
        Some(seen),
        "the time status saw meanwhile counts in the new state"
    );
    assert!(licence.status().licensed());
}

#[test]
fn test_a_check_whose_save_fails_keeps_the_state_as_it_was() {
    let world = LicenceWorld::new();
    let licence = world.licensed();
    let before = licence.lock().state.clone();
    world.store.fail_saves();
    world.clock.advance(1.hour());
    assert!(licence.check().is_err(), "nothing saved, nothing changed");
    let after = licence.lock().state.clone();
    assert_eq!(after.token, before.token);
    assert_eq!(after.last_check, before.last_check);
}
