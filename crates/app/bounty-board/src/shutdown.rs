/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.685312
+ Revised: 	2026/12/21 12:30:08.192184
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
    match catch_unwind(AssertUnwindSafe(step)) {
        Ok(Ok(())) => tracing::debug!(target: TARGET, step = name, "done"),
        // Python's words: its one release of everything failed as a whole (design-decisions.md)
        Ok(Err(error)) => {
            tracing::error!(target: TARGET, step = name, %error, "releasing resources before closing failed");
        }
        Err(panic) => {
            let bug = bounty_board_core::panics::panic_text(&*panic);
            tracing::error!(target: TARGET, step = name, bug, "releasing resources before closing failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Shutdown, StepFn};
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
        shutdown.run("the window was closed", Duration::ZERO);
        shutdown.run("the session ended", Duration::ZERO);
        assert_eq!(*order.lock().expect("unpoisoned"), ["first", "last"]);
        assert!(shutdown.finished());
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
