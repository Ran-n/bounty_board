/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.231598
+ Revised: 	2026/12/23 15:00:29.246451
*/

//! The ported cases of `tests/ui/test_background_work.py`, `test_ui_fixes.py` and `test_loader.py` about
//! `background::run`.

use super::{Blank, until, window};
use crate::background::{self, Gate, Job, JobError, SaveUnderWay, finish_saves, saves_under_way};
use bounty_board_alerts::NotifyError;
use bounty_board_core::log_capture::logs_at;
use gpui::{AppContext, TestAppContext};
use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use tracing::Level;

type Outcomes<T> = Vec<Result<T, JobError<NotifyError>>>;

/// What `work` came to on the view, and what was logged meanwhile.
fn ran<T: Send + 'static>(
    cx: &mut TestAppContext,
    job: Job,
    work: impl FnOnce() -> Result<T, NotifyError> + Send + 'static,
) -> (Outcomes<T>, String) {
    let (view, cx) = window(cx);
    let outcome: Rc<RefCell<Outcomes<T>>> = Rc::default();
    let ((), log) = logs_at(Level::WARN, || {
        view.update(cx, |_, cx| {
            let outcome = Rc::clone(&outcome);
            background::run(job, cx, work, move |_, result, _| {
                outcome.borrow_mut().push(result);
            });
        });
        assert!(outcome.borrow().is_empty(), "the handler doesn't wait");
        until(cx, "the outcome", |_| !outcome.borrow().is_empty());
    });
    (outcome.take(), log)
}

/// Waiting for a server inside a handler froze the whole window.
#[gpui::test]
fn regression_work_runs_on_a_named_thread_and_the_outcome_comes_back_on_the_page_loop(
    cx: &mut TestAppContext,
) {
    let here = thread::current().id();
    let (outcome, _) = ran(cx, Job::new("bounty-board-test-work"), move || {
        let thread = thread::current();
        Ok((thread.name().map(str::to_owned), thread.id() == here))
    });
    let name = Some("bounty-board-test-work".to_owned());
    assert_eq!(outcome, [Ok((name, false))]);
}

/// A panic on the worker would end the thread silently and leave the control dimmed for good.
#[gpui::test]
fn regression_a_bug_in_the_work_is_logged_in_full_and_still_reported(cx: &mut TestAppContext) {
    let (outcome, log) = ran::<()>(cx, Job::new("bounty-board-x"), || panic!("boom"));
    assert_eq!(outcome, [Err(JobError::Bug)]);
    assert!(log.contains("ERROR") && log.contains("boom"), "{log}");
    let bug = outcome[0].as_ref().expect_err("a bug");
    assert_eq!(
        bug.text(ToString::to_string),
        bounty_board_i18n::t("failure.bug")
    );
}

#[gpui::test]
fn test_an_expected_failure_is_a_warning_without_a_traceback(cx: &mut TestAppContext) {
    let refused = || Err::<(), _>(NotifyError("no".to_owned()));
    let (outcome, log) = ran(cx, Job::new("bounty-board-x"), refused);
    assert!(matches!(&outcome[0], Err(JobError::Expected(error)) if error.0 == "no"));
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(log.contains("WARN"), "{log}");
}

#[gpui::test]
fn test_a_label_names_the_work_in_the_log(cx: &mut TestAppContext) {
    let refused = || Err::<(), _>(NotifyError("no".to_owned()));
    let job = Job::new("thread").label("the read of event 7");
    let (_, log) = ran(cx, job, refused);
    assert!(log.contains("the read of event 7 failed"), "{log}");
}

/// The window may close while the thread waits; what came of the work has nowhere to go.
#[gpui::test]
fn regression_a_closed_window_is_logged_not_raised(cx: &mut TestAppContext) {
    let (_, log) = after_closing(cx);
    assert!(log.contains("its window is closed"), "{log}");
}

#[gpui::test]
fn test_nothing_is_shown_once_the_window_is_closing(cx: &mut TestAppContext) {
    let (shown, log) = after_closing(cx);
    assert_eq!(shown, Vec::<i32>::new());
    assert!(log.contains("outcome of bounty-board-x not shown"), "{log}");
}

/// What was shown, and the log, of work that ends once its view is gone.
fn after_closing(cx: &mut TestAppContext) -> (Vec<i32>, String) {
    let view = cx.new(|_| Blank);
    let shown: Rc<RefCell<Vec<i32>>> = Rc::default();
    let waiting = Rc::new(());
    let (go, wait) = mpsc::channel::<()>();
    let ((), log) = logs_at(Level::INFO, || {
        view.update(cx, |_, cx| {
            let shown = Rc::clone(&shown);
            let work = move || {
                wait.recv().expect("told to go on");
                Ok::<_, NotifyError>(1)
            };
            let held = Rc::clone(&waiting);
            background::run(Job::new("bounty-board-x"), cx, work, move |_, result, _| {
                let _held = held;
                shown.borrow_mut().extend(result.ok());
            });
        });
        drop(view);
        cx.run_until_parked();
        go.send(()).expect("the work waits");
        // What would have shown it goes unused: once it is dropped, nothing is to come.
        until(cx, "the end", |_| Rc::strong_count(&waiting) == 1);
    });
    (shown.take(), log)
}

#[gpui::test]
fn test_work_behind_a_gate_runs_one_at_a_time(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let gate = Gate::new(1);
    let (inside, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let finished = Rc::new(RefCell::new(0));
    view.update(cx, |_, cx| {
        for _ in 0..3 {
            let (inside, most) = (Arc::clone(&inside), Arc::clone(&most));
            let finished = Rc::clone(&finished);
            let work = move || {
                most.fetch_max(inside.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(50));
                inside.fetch_sub(1, Ordering::SeqCst);
                Ok::<_, NotifyError>(())
            };
            let job = Job::new("gated").gate(&gate);
            background::run(job, cx, work, move |_, _, _| *finished.borrow_mut() += 1);
        }
    });
    until(cx, "all three", |_| *finished.borrow() == 3);
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

/// Every event listed started a thread of its own, most of them only to wait: hundreds in a wide radius.
#[gpui::test]
fn regression_jobs_waiting_at_a_gate_have_no_thread(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let gate = Gate::new(2);
    let threads = Arc::new(Mutex::new(HashSet::new()));
    let done = Rc::new(RefCell::new(Vec::new()));
    view.update(cx, |_, cx| {
        for turn in 0..20 {
            let (threads, done) = (Arc::clone(&threads), Rc::clone(&done));
            let work = move || {
                threads.lock().unwrap().insert(thread::current().id());
                thread::sleep(Duration::from_millis(5));
                Ok::<_, NotifyError>(())
            };
            let job = Job::new("gated").gate(&gate);
            background::run(job, cx, work, move |_, _, _| done.borrow_mut().push(turn));
        }
    });
    until(cx, "all of them", |_| done.borrow().len() == 20);
    assert!(threads.lock().unwrap().len() <= 2);
}

#[gpui::test]
fn unit_a_panic_behind_a_gate_lets_the_next_one_in(cx: &mut TestAppContext) {
    let gate = Gate::new(1);
    let (broken, _) = ran::<()>(cx, Job::new("gated").gate(&gate), || panic!("boom"));
    assert_eq!(broken, [Err(JobError::Bug)]);
    let (next, _) = ran(cx, Job::new("gated").gate(&gate), || Ok(7));
    assert_eq!(next, [Ok(7)]);
}

/// The shutdown waits for the saves under way, as long as it is let; one counted from before its thread starts.
/// The only test of this binary that counts saves, so none of another one is waited for here.
#[gpui::test]
fn lifecycle_a_save_under_way_is_waited_for_at_quit_up_to_a_bound(cx: &mut TestAppContext) {
    assert!(finish_saves(Duration::ZERO), "none at first");
    let held = SaveUnderWay::begin();
    assert_eq!(saves_under_way(), 1);
    assert!(!finish_saves(Duration::from_millis(50)), "the bound holds");
    let ended = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        drop(held);
    });
    assert!(finish_saves(Duration::from_secs(10)));
    ended.join().expect("no panic");
    let (view, cx) = window(cx);
    let (go, gone) = mpsc::channel::<()>();
    view.update(cx, |_, cx| {
        let job = Job::new("bounty-board-save").awaited_at_quit();
        let work = move || gone.recv().map_err(|_| NotifyError("no word".to_owned()));
        background::run(job, cx, work, |_, _, _| {});
    });
    assert_eq!(saves_under_way(), 1, "counted before its thread works");
    assert!(!finish_saves(Duration::from_millis(50)));
    go.send(()).expect("the job waits for the word");
    assert!(finish_saves(Duration::from_secs(10)), "its work ended");
    let read = Job::new("bounty-board-read");
    view.update(cx, |_, cx| {
        background::run(read, cx, || Ok::<_, NotifyError>(()), |_, _, _| {});
    });
    assert_eq!(saves_under_way(), 0, "a read isn't waited for");
}
