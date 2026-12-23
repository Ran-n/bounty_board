/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:16:45.606409
+ Revised: 	2026/12/16 04:26:14.493581
*/

//! What the automatic entries call without holding their own locks (as Python's `_tell` and `_apply_rules` did): a
//! listener may subscribe another, the rules may be replaced while they run; and the clock offset's log rounding.

use super::auto_world::{EVENT, World, opens};
use crate::AutoEntries;
use crate::testing::EntriesUow;
use crate::timer::warm_up::whole_ms;
use jiff::SignedDuration;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

/// Runs `work` on a thread of its own; fails the test when it hasn't ended in time (a lock taken twice).
fn ends(work: impl FnOnce() + Send + 'static) {
    let (done, ended) = mpsc::channel();
    std::thread::spawn(move || {
        work();
        done.send(()).expect("the test waits");
    });
    ended
        .recv_timeout(Duration::from_secs(20))
        .expect("ended, not stuck on a lock");
}

#[test]
fn unit_a_listener_can_subscribe_another_while_being_told() {
    let world = Arc::new(World::new());
    world.auto.arm(world.wired.ran, EVENT).unwrap();
    let heard: Arc<Mutex<Vec<&str>>> = Arc::default();
    let (auto, hearing) = (Arc::downgrade(&world.auto), Arc::clone(&heard));
    world.auto.subscribe(Box::new(move || {
        hearing.lock().unwrap().push("first");
        let later = Arc::clone(&hearing);
        let auto = Weak::upgrade(&auto).expect("the automatic entries");
        auto.subscribe(Box::new(move || later.lock().unwrap().push("second")));
    }));
    world.at(opens());
    let telling = Arc::clone(&world);
    ends(move || {
        telling.auto.tick().unwrap();
    });
    // the one subscribed meanwhile hears from the next change on
    assert_eq!(*heard.lock().unwrap(), ["first"]);
}

#[test]
fn unit_the_rules_can_be_replaced_while_they_run() {
    let world = World::new();
    let auto: Arc<OnceLock<Weak<AutoEntries<EntriesUow>>>> = Arc::default();
    let replaced: Arc<Mutex<usize>> = Arc::default();
    let (replacing, runs) = (Arc::clone(&auto), Arc::clone(&replaced));
    world.auto.follow_rules(Box::new(move || {
        let auto = replacing.get().and_then(Weak::upgrade).expect("set");
        let runs = Arc::clone(&runs);
        auto.follow_rules(Box::new(move || {
            *runs.lock().unwrap() += 1;
            Ok(0)
        }));
        Ok(0)
    }));
    auto.set(Arc::downgrade(&world.auto)).expect("set once");
    world.auto.rules_due();
    let applying = Arc::clone(&world.auto);
    ends(move || applying.apply_rules());
    // the replacement runs on the next pass, without replacing itself again
    world.auto.rules_due();
    world.auto.apply_rules();
    assert_eq!(*replaced.lock().unwrap(), 1);
}

#[test]
fn unit_the_clock_offset_is_logged_in_whole_ms_rounded_as_python_does() {
    let cases = [
        (400, 0),
        (500, 0),
        (600, 1),
        (1_500, 2),
        (2_500, 2),
        (-400, 0),
        (-500, 0),
        (-1_500, -2),
        (-2_500, -2),
        (-2_600, -3),
        (1_234_499, 1_234),
        // the float puts these off the tie, as in Python
        (501_500, 501),
        (-501_500, -501),
        (503_500, 503),
        (2_000_500, 2_001),
    ];
    for (micros, ms) in cases {
        assert_eq!(
            whole_ms(SignedDuration::from_micros(micros)),
            ms,
            "{micros} µs"
        );
    }
}
