/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.685312
+ Revised: 	2026/12/21 15:42:44.230388
*/

//! The one shutdown every quit path goes through (docs/architecture.md, "Threads and shutdown"): the steps run
//! once, in the order they were added, each even when one before it failed or panicked (logged). A second quit
//! path that arrives meanwhile waits for the first to finish, so the session's end never returns while a step
//! still runs.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Condvar, Mutex, PoisonError},
    time::Duration,
};

const TARGET: &str = "bounty_board::exit";

/// One shutdown step: its work, which says why it failed when it did.
pub type StepFn = Box<dyn FnOnce() -> Result<(), String> + Send>;

type Step = (&'static str, StepFn);

#[derive(Default)]
pub struct Shutdown {
    steps: Mutex<Option<Vec<Step>>>,
    finished: Mutex<bool>,
    done: Condvar,
}

impl Shutdown {
    pub fn new() -> Self {
        Self {
            steps: Mutex::new(Some(Vec::new())),
            ..Self::default()
        }
    }

    /// Add a step, run after those added before it. Added after the shutdown began, it runs at once.
    pub fn add(
        &self,
        name: &'static str,
        step: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) {
        let mut steps = self.steps.lock().unwrap_or_else(PoisonError::into_inner);
        match steps.as_mut() {
            Some(steps) => steps.push((name, Box::new(step))),
            None => {
                drop(steps);
                run_step(name, Box::new(step));
            }
        }
    }

    /// Run every step for `reason`; a later call waits up to `wait` for the first to finish.
    pub fn run(&self, reason: &'static str, wait: Duration) {
        let steps = self
            .steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(steps) = steps else {
            self.wait_until_finished(wait);
            return;
        };
        tracing::info!(target: TARGET, reason, "shutting down");
        for (name, step) in steps {
            run_step(name, step);
        }
        *self.finished.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.done.notify_all();
    }

    /// Whether every step has run.
    pub fn finished(&self) -> bool {
        *self.finished.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_until_finished(&self, wait: Duration) {
        let finished = self.finished.lock().unwrap_or_else(PoisonError::into_inner);
        let (finished, timeout) = self
            .done
            .wait_timeout_while(finished, wait, |finished| !*finished)
            .unwrap_or_else(PoisonError::into_inner);
        if timeout.timed_out() && !*finished {
            tracing::warn!(target: TARGET, "the shutdown did not finish in time");
        }
    }
}

fn run_step(name: &'static str, step: StepFn) {
    match attempt(step) {
        Ok(()) => tracing::debug!(target: TARGET, step = name, "done"),
        // Python's `__main__.shutdown`: the steps after it still run
        Err(error) => {
            tracing::error!(target: TARGET, step = name, %error, "stopping the {name} failed")
        }
    }
}

/// The work of letting one resource go, which says why it failed when it did; it may run more than once.
pub type Work<'a> = Box<dyn Fn() -> Result<(), String> + 'a>;

/// One resource the app lets go of at the end: its name, and the work.
pub type Release<'a> = (&'static str, Work<'a>);

/// Let go of every one of `releases`, in their order, each even when one before it failed or panicked, as the Python
/// app's `Container.close` does: each failure is logged with its error, then one line says how it went. Safe to run
/// more than once. Returns how many failed.
pub fn release_all(releases: &[Release<'_>]) -> usize {
    let mut failed = 0;
    for (name, release) in releases {
        match attempt(release) {
            Ok(()) => tracing::debug!(target: TARGET, step = name, "released"),
            Err(error) => {
                failed += 1;
                tracing::error!(target: TARGET, step = name, %error, "closing the {name} failed");
            }
        }
    }
    if failed == 0 {
        tracing::info!(target: TARGET, "resources released");
    } else {
        tracing::error!(target: TARGET, "resources released, {failed} step(s) failed");
    }
    failed
}

/// Run `step`, a panic in it said as its failure.
fn attempt(step: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    match catch_unwind(AssertUnwindSafe(step)) {
        Ok(outcome) => outcome,
        Err(panic) => Err(bounty_board_core::panics::panic_text(&*panic).to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Release, Shutdown, StepFn, release_all};
    use bounty_board_core::log_capture::logs_at;
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };

    type Order = Arc<Mutex<Vec<&'static str>>>;

    fn recorder() -> (Order, impl Fn(&'static str) -> StepFn) {
        let order = Arc::new(Mutex::new(Vec::new()));
        let seen = order.clone();
        let step = move |name: &'static str| {
            let seen = seen.clone();
            Box::new(move || {
                seen.lock().expect("unpoisoned").push(name);
                Ok(())
            }) as StepFn
        };
        (order, step)
    }

    #[test]
    fn lifecycle_steps_run_once_in_order_even_after_a_failure_or_a_panic() {
        let (order, step) = recorder();
        let shutdown = Shutdown::new();
        shutdown.add("first", step("first"));
        shutdown.add("fails", || Err("it broke".to_owned()));
        shutdown.add("panics", || panic!("a bug"));
        shutdown.add("last", step("last"));
        let ((), log) = logs_at(tracing::Level::DEBUG, || {
            shutdown.run("the window was closed", Duration::ZERO);
            shutdown.run("the session ended", Duration::ZERO);
        });
        assert_eq!(*order.lock().expect("unpoisoned"), ["first", "last"]);
        assert!(shutdown.finished());
        assert!(
            log.contains("stopping the fails failed") && log.contains("it broke"),
            "{log}"
        );
        assert!(
            log.contains("stopping the panics failed") && log.contains("a bug"),
            "{log}"
        );
        assert_eq!(log.matches("shutting down").count(), 1, "{log}");
    }

    #[test]
    fn lifecycle_releases_run_in_order_each_after_a_failure_and_are_summed_up() {
        let order = Mutex::new(Vec::new());
        let first = || {
            order.lock().expect("unpoisoned").push("first");
            Ok(())
        };
        let fails = || Err("it broke".to_owned());
        let panics = || -> Result<(), String> { panic!("stuck") };
        let last = || {
            order.lock().expect("unpoisoned").push("last");
            Ok(())
        };
        let releases: [Release<'_>; 4] = [
            ("first", Box::new(first)),
            ("page window", Box::new(fails)),
            ("scheduler", Box::new(panics)),
            ("last", Box::new(last)),
        ];
        let (failed, log) = logs_at(tracing::Level::INFO, || release_all(&releases));
        assert_eq!(failed, 2);
        assert_eq!(*order.lock().expect("unpoisoned"), ["first", "last"]);
        assert!(
            log.contains("closing the page window failed") && log.contains("it broke"),
            "{log}"
        );
        assert!(
            log.contains("closing the scheduler failed") && log.contains("stuck"),
            "{log}"
        );
        assert!(
            log.contains("ERROR") && log.contains("resources released, 2 step(s) failed"),
            "{log}"
        );
        let (failed, log) = logs_at(tracing::Level::INFO, || release_all(&releases[..1]));
        assert_eq!(failed, 0);
        assert!(
            log.contains("INFO") && log.contains("resources released") && !log.contains("failed"),
            "{log}"
        );
    }

    #[test]
    fn lifecycle_a_second_quit_path_waits_for_the_first() {
        let shutdown = Arc::new(Shutdown::new());
        shutdown.add("slow", || {
            std::thread::sleep(Duration::from_millis(300));
            Ok(())
        });
        let first = shutdown.clone();
        let running = std::thread::spawn(move || first.run("Ctrl+C", Duration::ZERO));
        while !shutdown.steps.lock().expect("unpoisoned").is_none() {
            std::thread::yield_now();
        }
        shutdown.run("the session ended", Duration::from_secs(5));
        assert!(shutdown.finished(), "returned only once the steps had run");
        running.join().expect("no panic");
    }

    #[test]
    fn lifecycle_a_step_added_after_the_shutdown_runs_at_once() {
        let (order, step) = recorder();
        let shutdown = Shutdown::new();
        shutdown.run("the window was closed", Duration::ZERO);
        shutdown.add("late", step("late"));
        assert_eq!(*order.lock().expect("unpoisoned"), ["late"]);
    }
}
