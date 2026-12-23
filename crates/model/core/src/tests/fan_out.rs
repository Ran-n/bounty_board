/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.154877
+ Revised: 	2026/12/15 13:51:29.560422
*/

//! Ported from `tests/application/test_fan_out.py`: work side by side on a bounded set of threads, outcomes in
//! the items' order, each failure kept with its item, and the stop honoured.

use super::barrier::{Barrier, WAIT};
use crate::fan_out::{Failure, Outcome, Plan, call, fan_out, fan_out_all, report_lost};
use crate::log_capture::logs_at;
use crate::panics::panic_text;
use crate::stop::StopSignal;
use proptest::prelude::*;
use std::{
    sync::{Mutex, PoisonError, mpsc},
    thread,
    time::Duration,
};

type Never = std::convert::Infallible;

fn plan(workers: usize) -> Plan<'static> {
    Plan::new(workers, "t")
}

#[test]
fn test_nothing_to_do_yields_nothing() {
    let outcomes = fan_out_all(Vec::<i32>::new(), |item| Ok::<_, Never>(*item), &plan(4));
    assert!(outcomes.is_empty());
}

/// Each item waits for all the others: one after another, the barrier would never open.
#[test]
fn test_the_items_really_run_at_once() {
    let barrier = Barrier::new(4);
    let outcomes = fan_out_all((0..4).collect(), |_| barrier.wait(), &plan(4));
    let errors: Vec<Option<&&str>> = outcomes.iter().map(Outcome::error).collect();
    assert_eq!(errors, [None; 4]);
}

#[test]
fn test_outcomes_keep_the_items_order_whatever_finishes_first() {
    let (done, finished) = (Mutex::new(Vec::new()), mpsc::channel::<usize>());
    let (tell, heard) = finished;
    let heard = Mutex::new(heard);
    let work = |item: &usize| {
        if *item == 0 {
            // The first item ends last, for certain: it waits for every other one.
            let heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
            for _ in 1..4 {
                heard
                    .recv_timeout(WAIT)
                    .map_err(|_| "the others never finished")?;
            }
        }
        done.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(*item);
        if *item != 0 {
            tell.send(*item).map_err(|_| "nobody listens")?;
        }
        Ok::<_, &str>(*item * 10)
    };
    let outcomes = fan_out_all((0..4).collect(), work, &plan(4));
    assert_eq!(
        done.lock().unwrap_or_else(PoisonError::into_inner).last(),
        Some(&0)
    );
    let pairs: Vec<(usize, Option<usize>)> = outcomes
        .iter()
        .map(|o| (o.item, o.value().copied()))
        .collect();
    assert_eq!(
        pairs,
        [(0, Some(0)), (1, Some(10)), (2, Some(20)), (3, Some(30))]
    );
}

#[test]
fn test_no_more_than_the_given_workers_run_at_once() {
    let (running, most) = (Mutex::new(0), Mutex::new(0));
    let together = Barrier::new(3); // three must be running at once to get past it: no fewer
    let work = |_: &i32| {
        {
            let mut now = running.lock().unwrap_or_else(PoisonError::into_inner);
            *now += 1;
            let mut top = most.lock().unwrap_or_else(PoisonError::into_inner);
            *top = (*top).max(*now);
        }
        let passed = together.wait();
        *running.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        passed
    };
    let outcomes = fan_out_all((0..12).collect(), work, &plan(3));
    let errors: Vec<Option<&&str>> = outcomes.iter().map(Outcome::error).collect();
    assert_eq!(errors, [None; 12]);
    assert_eq!(*most.lock().unwrap_or_else(PoisonError::into_inner), 3); // and no more
}

#[test]
fn test_a_failure_stays_with_its_item_and_the_others_still_run() {
    let work = |item: &i32| {
        if *item == 1 {
            Err("page gone")
        } else {
            Ok(*item)
        }
    };
    let outcomes = fan_out_all((0..3).collect(), work, &plan(3));
    let values: Vec<Option<i32>> = outcomes.iter().map(|o| o.value().copied()).collect();
    assert_eq!(values, [Some(0), None, Some(2)]);
    assert_eq!(outcomes[1].error(), Some(&"page gone"));
    assert_eq!(outcomes[1].clone().into_result(), Err("page gone"));
    assert_eq!(outcomes[2].clone().into_result(), Ok(2));
}

#[test]
fn test_stop_set_before_the_start_runs_nothing() {
    let (stop, ran) = (StopSignal::new(), Mutex::new(Vec::new()));
    stop.set();
    let work = |item: &i32| {
        ran.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(*item);
        Ok::<_, Never>(())
    };
    let outcomes = fan_out_all((0..5).collect(), work, &plan(2).stopped_by(&stop));
    assert!(
        outcomes.is_empty()
            && ran
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
    );
}

#[test]
fn test_stop_skips_the_items_not_yet_started() {
    let (stop, ran) = (StopSignal::new(), Mutex::new(Vec::new()));
    let work = |item: &i32| {
        ran.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(*item);
        if *item == 0 {
            stop.set();
        }
        Ok::<_, Never>(*item)
    };
    let (outcomes, logged) = logs_at(tracing::Level::DEBUG, || {
        fan_out_all((0..20).collect(), work, &plan(1).stopped_by(&stop))
    });
    assert_eq!(outcomes.iter().map(|o| o.item).collect::<Vec<_>>(), [0]);
    assert_eq!(*ran.lock().unwrap_or_else(PoisonError::into_inner), [0]);
    assert!(
        logged.contains("t: stopped with 1 of 20 item(s) done"),
        "{logged}"
    );
}

#[test]
fn test_worker_threads_carry_the_name() {
    let name = |_: &&str| Ok::<_, Never>(thread::current().name().unwrap_or_default().to_owned());
    let outcomes = fan_out_all(vec!["x"], name, &Plan::new(2, "ticket-page"));
    assert!(
        outcomes[0]
            .value()
            .is_some_and(|name| name.starts_with("ticket-page"))
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn property_every_item_comes_back_once_in_order_with_its_own_value_or_failure(
        items in proptest::collection::vec((0_u64..=3, any::<bool>()), 0..=12),
        workers in 1_usize..=6,
    ) {
        let work = |item: &usize| {
            let (delay, fails) = items[*item];
            thread::sleep(Duration::from_millis(delay));
            if fails { Err(*item) } else { Ok(-i64::try_from(*item).unwrap_or_default()) }
        };
        let outcomes = fan_out_all((0..items.len()).collect(), work, &plan(workers));
        prop_assert_eq!(outcomes.iter().map(|o| o.item).collect::<Vec<_>>(), (0..items.len()).collect::<Vec<_>>());
        for o in &outcomes {
            prop_assert_eq!(o.error().is_some(), items[o.item].1);
            let expected = (!items[o.item].1).then(|| -i64::try_from(o.item).unwrap_or_default());
            prop_assert_eq!(o.value().copied(), expected);
        }
    }
}

#[test]
fn unit_a_caller_that_leaves_early_still_waits_for_the_queued_items() {
    let ran = Mutex::new(0);
    let work = |item: &i32| {
        *ran.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        if *item == 0 {
            Err("unexpected")
        } else {
            Ok(*item)
        }
    };
    let first: Option<Outcome<i32, i32, &str>> =
        fan_out((0..6).collect(), work, &plan(2), |outcomes| outcomes.next());
    assert_eq!(first.map(Outcome::into_result), Some(Err("unexpected")));
    assert_eq!(*ran.lock().unwrap_or_else(PoisonError::into_inner), 6);
}

#[test]
fn unit_jobs_without_an_argument_are_called() {
    let jobs: Vec<fn() -> Result<i32, Never>> = vec![|| Ok(1), || Ok(2)];
    let outcomes = fan_out_all(jobs, call, &plan(2));
    assert_eq!(
        outcomes
            .iter()
            .map(|o| o.value().copied())
            .collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
}

/// Python keeps any exception with its item and still yields the items after it; a panic in the work is the
/// Rust bug, kept the same way, whether one worker or several run the items.
#[test]
fn unit_a_bug_in_the_work_stays_with_its_item_and_the_others_still_come() {
    for workers in [1, 3] {
        let outcomes = fan_out_all(
            (0..4).collect(),
            |item: &i32| {
                assert!(*item != 1, "a bug in the work");
                if *item == 2 {
                    Err("page gone")
                } else {
                    Ok(*item * 10)
                }
            },
            &plan(workers),
        );
        let items: Vec<i32> = outcomes.iter().map(|o| o.item).collect();
        assert_eq!(items, [0, 1, 2, 3], "{workers} worker(s)");
        let bugs: Vec<Option<&str>> = outcomes.iter().map(Outcome::bug).collect();
        assert_eq!(bugs, [None, Some("a bug in the work"), None, None]);
        let errors: Vec<Option<&&str>> = outcomes.iter().map(Outcome::error).collect();
        assert_eq!(errors, [None, None, Some(&"page gone"), None]);
        let values: Vec<Option<i32>> = outcomes.iter().map(|o| o.value().copied()).collect();
        assert_eq!(values, [Some(0), None, None, Some(30)]);
        assert_eq!(
            outcomes[1].result,
            Err(Failure::Bug("a bug in the work".to_owned()))
        );
    }
}

/// Python's `Outcome.result()` raises the kept exception again; taking a bug's result panics on the caller.
#[test]
fn unit_taking_the_result_of_a_bug_raises_it_again_on_the_caller() {
    let outcome: Outcome<i32, i32, &str> = Outcome {
        item: 1,
        result: Err(Failure::Bug("a bug in the work".to_owned())),
    };
    let raised = std::panic::catch_unwind(|| outcome.into_result()).err();
    let text = raised.as_deref().map(panic_text);
    assert_eq!(text, Some("a bug in the work"));
}

/// A panic that says something other than text is still a bug of its item.
#[test]
fn unit_a_panic_without_text_is_named_a_panic() {
    let outcomes = fan_out_all(
        vec![0],
        |_: &i32| -> Result<i32, Never> { std::panic::panic_any(5_u8) },
        &plan(1),
    );
    assert_eq!(outcomes[0].bug(), Some("a panic"));
    let owned = std::panic::catch_unwind(|| std::panic::panic_any(String::from("owned"))).err();
    assert_eq!(owned.as_deref().map(panic_text), Some("owned"));
}

#[test]
fn unit_a_stop_signal_wakes_who_waits_and_can_be_taken_back() {
    let stop = StopSignal::new();
    assert!(!stop.wait(Duration::from_millis(1)));
    let other = stop.clone();
    let waiter = thread::spawn(move || other.wait(WAIT));
    stop.set();
    assert!(waiter.join().unwrap_or_default() && stop.is_set());
    stop.clear();
    assert!(!stop.is_set());
}

/// A worker's outcome with nobody to take it (it can't happen: the outcomes outlive the workers) is logged.
#[test]
fn unit_an_outcome_with_nobody_to_take_it_is_logged() {
    let (send, received) = mpsc::channel::<u8>();
    drop(received);
    let ((), logged) = logs_at(tracing::Level::ERROR, || report_lost(send.send(1), 3, "t"));
    assert!(
        logged.contains("t: the outcome of item 3 had nobody to go to"),
        "{logged}"
    );
    let (send, _received) = mpsc::channel::<u8>();
    let ((), logged) = logs_at(tracing::Level::ERROR, || report_lost(send.send(1), 3, "t"));
    assert!(logged.is_empty(), "{logged}");
}
