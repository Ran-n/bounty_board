/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:51:27.611306
+ Revised: 	2026/12/15 21:06:10.879198
*/

//! The store transaction around the players' lookup: over before anything is sent (Python's `with self._uow()`
//! closed before the first mail).

use super::super::world::{Uow, World, id};
use super::{email, sending};
use crate::Alert;
use crate::dispatch::PlayerDelivery;
use crate::notify::{Batching, Message, Notifier, NotifyError, PersonalNotifier};
use crate::player_alerts::PlayerAlerts;
use crate::text::AlertText;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::{Attendance, AttendanceStore, PlayerStore, Players};
use bounty_board_settings::Settings;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The world's store, counting the transactions open.
#[derive(Clone)]
struct Counting {
    inner: Uow,
    open: Arc<AtomicUsize>,
}

/// One counted transaction: no longer open once committed or dropped.
struct CountedWork {
    inner: Option<<Uow as UnitOfWorkFactory>::Work>,
    open: Arc<AtomicUsize>,
}

impl UnitOfWorkFactory for Counting {
    type Work = CountedWork;

    fn begin(&self) -> Result<CountedWork, StoreError> {
        let inner = self.inner.begin()?;
        self.open.fetch_add(1, Ordering::SeqCst);
        Ok(CountedWork {
            inner: Some(inner),
            open: Arc::clone(&self.open),
        })
    }
}

impl CountedWork {
    fn work(&mut self) -> &mut <Uow as UnitOfWorkFactory>::Work {
        self.inner.as_mut().unwrap()
    }
}

impl Drop for CountedWork {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::SeqCst);
    }
}

impl UnitOfWork for CountedWork {
    fn commit(mut self) -> Result<(), StoreError> {
        self.inner.take().unwrap().commit()
    }
}

impl Players for CountedWork {
    fn players(&mut self) -> &mut dyn PlayerStore {
        Players::players(self.work())
    }
}

impl Attendance for CountedWork {
    fn attendance(&mut self) -> &mut dyn AttendanceStore {
        Attendance::attendance(self.work())
    }
}

/// An email channel that notes how many transactions were open at each send.
struct Watching {
    open: Arc<AtomicUsize>,
    seen: Mutex<Vec<usize>>,
}

impl Notifier for Watching {
    fn channel(&self) -> &str {
        "email"
    }

    fn batching(&self) -> Batching {
        Batching::Together
    }

    fn is_enabled(&self, _: &Settings) -> bool {
        true
    }

    fn send(&self, _: &Message, _: &Settings) -> Result<(), NotifyError> {
        unreachable!("only the players' addresses are sent to")
    }
}

impl PersonalNotifier for Watching {
    fn send_to(&self, _: &str, _: &Message, _: &Settings) -> Result<(), NotifyError> {
        let open = self.open.load(Ordering::SeqCst);
        self.seen.lock().unwrap().push(open);
        Ok(())
    }

    fn main_address(&self, _: &Settings) -> String {
        String::new()
    }
}

#[test]
fn regression_no_transaction_is_open_while_the_alerts_go_out() {
    // send_test kept its transaction through every send: a mail server's 30 s held the database.
    let world = World::new();
    let ana = id(&world.player(&email("ana@x.test")));
    let open = Arc::new(AtomicUsize::new(0));
    let watching = Arc::new(Watching {
        open: Arc::clone(&open),
        seen: Mutex::default(),
    });
    let counting = Counting {
        inner: world.uow.clone(),
        open: Arc::clone(&open),
    };
    let players = PlayerAlerts::new(counting, vec![watching.clone()], world.entries.clone());
    let test = [AlertText::shared().test()];
    let sent = sending(&world, &test, |out| players.send_test(ana, out)).unwrap();
    assert_eq!(sent.len(), 1);
    let armed = Alert {
        player_ids: vec![ana],
        ..AlertText::shared().test()
    };
    let sent = sending(&world, &[armed], |out| players.send(out));
    assert_eq!(sent.len(), 1);
    assert_eq!(*watching.seen.lock().unwrap(), [0, 0]);
    assert_eq!(open.load(Ordering::SeqCst), 0);
}
