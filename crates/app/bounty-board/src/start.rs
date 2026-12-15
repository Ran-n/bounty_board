/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.728073
+ Revised: 	2026/12/15 10:34:28.846063
*/

//! A run of the app, once the log is open: take the one-copy lock (or hand over to the copy that has it), wire
//! every quit path to the shutdown steps, and open the window.
//!
//! The shutdown steps of this phase, in the Python app's order (docs/architecture.md): release the instance
//! lock, then the installer's mark. The later phases add theirs before these.

use crate::{
    console,
    instance::{self, Instance},
    options::{Options, Start},
    paths::DataFolder,
    running_mark::RunningMark,
    shutdown::Shutdown,
};
use bounty_board_ui_workspace::{Hooks, LaunchOptions};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// How long a quit path that arrives second waits for the steps the first one runs.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(4);
const TARGET: &str = "bounty_board::startup";

/// Run until the window quits; `Err` says why the app couldn't start.
pub fn run(options: &Options, data: &DataFolder) -> Result<(), String> {
    let lock = instance::acquire(&data.instance_lock(), data.instance_port())
        .map_err(|error| format!("Bounty Board couldn't take its instance lock: {error}"))?;
    let Some(instance) = lock else {
        instance::ask_existing_to_show(&data.instance_port());
        return Ok(());
    };
    if options.start == Start::Minimized {
        tracing::info!(target: TARGET, "started minimized: the tray isn't ported yet, so the window shows");
    }
    let shutdown = Arc::new(Shutdown::new());
    let _steps_on_any_exit = RunOnDrop(shutdown.clone());
    let (quit_sender, quit_requests) = async_channel::unbounded();
    let (show_sender, show_requests) = async_channel::unbounded();
    console::watch(quit_sender.clone(), shutdown.clone());
    hold_instance(instance, show_sender, &shutdown);
    hold_running_mark(&shutdown);
    let stop_with = shutdown.clone();
    let hooks = Hooks {
        stop: Arc::new(move |reason| stop_with.run(reason, SHUTDOWN_WAIT)),
        quit_requests,
        show_requests,
        quit_sender,
    };
    bounty_board_ui_workspace::run(
        LaunchOptions {
            runner: options.runner,
            appearance: options.appearance,
        },
        hooks,
    )
}

/// Listen for second launches, and release the lock as a shutdown step.
fn hold_instance(mut instance: Instance, show: async_channel::Sender<()>, shutdown: &Shutdown) {
    let listened = instance.listen(move || {
        if show.try_send(()).is_err() {
            tracing::debug!(target: TARGET, "the window has quit; a second launch can't show it");
        }
    });
    if let Err(error) = listened {
        tracing::warn!(target: TARGET, %error, "second launches can't reach this copy");
    }
    let held = Mutex::new(Some(instance));
    shutdown.add("instance lock", move || {
        if let Some(mut instance) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            instance.release();
        }
        Ok(())
    });
}

fn hold_running_mark(shutdown: &Shutdown) {
    let held = Mutex::new(RunningMark::hold());
    shutdown.add("running mark", move || {
        if let Some(mark) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            mark.release();
        }
        Ok(())
    });
}

/// Runs the shutdown steps when the run ends any way at all, a panic included; after a quit they already ran.
struct RunOnDrop(Arc<Shutdown>);

impl Drop for RunOnDrop {
    fn drop(&mut self) {
        let reason = if std::thread::panicking() {
            "a fatal error"
        } else {
            "the window has quit"
        };
        self.0.run(reason, SHUTDOWN_WAIT);
    }
}

#[cfg(test)]
mod tests {
    use super::{RunOnDrop, Shutdown};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn lifecycle_a_fatal_error_still_runs_the_shutdown_steps() {
        let shutdown = Arc::new(Shutdown::new());
        let ran = Arc::new(AtomicBool::new(false));
        let step_ran = ran.clone();
        shutdown.add("step", move || {
            step_ran.store(true, Ordering::SeqCst);
            Ok(())
        });
        let guarded = shutdown.clone();
        let outcome = std::panic::catch_unwind(move || {
            let _steps_on_any_exit = RunOnDrop(guarded);
            panic!("a bug in the window");
        });
        assert!(outcome.is_err());
        assert!(ran.load(Ordering::SeqCst) && shutdown.finished());
    }
}
