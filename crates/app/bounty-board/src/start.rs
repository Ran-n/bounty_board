/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.728073
+ Revised: 	2026/12/21 10:54:37.236217
*/

//! A run of the app, once the log is open: take the one-copy lock (or hand over to the copy that has it), wire
//! every quit path to the shutdown steps, and open the window.
//!
//! The shutdown steps run in the Python app's order (docs/architecture.md): the tray, what works behind the window
//! ([`composition::hold`]), the instance lock, then the installer's mark.

#[cfg(feature = "test-driver")]
use crate::demo;
use crate::{
    composition::{self, Services},
    console,
    instance::{self, Instance},
    options::{Options, Start},
    paths::DataFolder,
    running_mark::RunningMark,
    shutdown::Shutdown,
    window,
};
use bounty_board_ui_workspace::{Hooks, LaunchOptions, Opening, Runner, Tray};
use bounty_board_windows::{
    tray::{TrayIcon, TrayMenu},
    updated_from,
};
use std::{
    fmt::Display,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// How long a quit path that arrives second waits for the steps the first one runs.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(4);
/// Until phase 4 gives the app its real adapters, a person's run would show made-up data or touch the user's own.
pub const NOT_YET: &str =
    "This build of Bounty Board isn't finished: only its tests can open the window so far.";
const TARGET: &str = "bounty_board::startup";

/// Run until the window quits; `Err` says why the app couldn't start.
pub fn run(options: &Options, data: &DataFolder) -> Result<(), String> {
    let lock = instance::acquire(&data.instance_lock(), data.instance_port())
        .map_err(|error| format!("Bounty Board couldn't take its instance lock: {error}"))?;
    let Some(mut instance) = lock else {
        instance::ask_existing_to_show(&data.instance_port());
        return Ok(());
    };
    let shutdown = Arc::new(Shutdown::new());
    let _steps_on_any_exit = RunOnDrop(shutdown.clone());
    let (quit_sender, quit_requests) = async_channel::unbounded();
    let (show_sender, show_requests) = async_channel::unbounded();
    console::watch(quit_sender.clone(), shutdown.clone());
    // At once: a second launch while this one still opens must be heard too.
    listen(&mut instance, show_sender.clone());
    let services = services(options.runner, data)?;
    let tray = hold_tray(&services, (show_sender, quit_sender.clone()), &shutdown);
    composition::hold(&services, &shutdown);
    hold_instance(instance, &shutdown);
    hold_running_mark(options.runner, &shutdown);
    composition::start(&services).map_err(|error| cannot_start(&error))?;
    let stop_with = shutdown.clone();
    let hooks = Hooks {
        stop: Arc::new(move |reason| stop_with.run(reason, SHUTDOWN_WAIT)),
        quit_requests,
        show_requests,
        quit_sender,
    };
    let wiring = window::Wiring {
        tray,
        appearance: options.appearance,
        runner: options.runner,
        quit: hooks.quit_sender.clone(),
        updated_from: updated_from(),
    };
    let setup = window::setup(&services, wiring);
    #[cfg(feature = "test-driver")]
    demo::late_window(&twists(options.runner), &hooks.quit_requests);
    bounty_board_ui_workspace::run(launch(options), setup, hooks)
}

/// The demo world's twists, in a run of the tests; [`services`] has refused the ones it doesn't know.
#[cfg(feature = "test-driver")]
fn twists(runner: Runner) -> Vec<demo::Twist> {
    match runner {
        Runner::TestDriver => demo::Twist::asked_for().unwrap_or_default(),
        Runner::Person => Vec::new(),
    }
}

/// How the window opens: in sight, or in the tray when started `--minimized`.
fn launch(options: &Options) -> LaunchOptions {
    LaunchOptions {
        runner: options.runner,
        opening: match options.start {
            Start::Shown => Opening::Shown,
            Start::Minimized => Opening::InTray,
        },
    }
}

fn cannot_start(error: &dyn Display) -> String {
    format!("Bounty Board couldn't start: {error}")
}

/// The app's use cases: on the demo world for the UI tests, and on the real one (phase 4) for a person.
fn services(runner: Runner, data: &DataFolder) -> Result<Services, String> {
    match runner {
        Runner::Person => Err(NOT_YET.to_owned()),
        #[cfg(feature = "test-driver")]
        Runner::TestDriver => {
            let twists = demo::Twist::asked_for()?;
            demo::open(data, &twists).map_err(|error| cannot_start(&error))
        }
        #[cfg(not(feature = "test-driver"))]
        Runner::TestDriver => Err(format!("No demo world for {}.", data.root().display())),
    }
}

/// Show the tray icon, whose menu opens the window, checks and quits. Without it the window can't be hidden.
fn hold_tray(
    services: &Services,
    (show, quit): (
        async_channel::Sender<()>,
        async_channel::Sender<&'static str>,
    ),
    shutdown: &Shutdown,
) -> Tray {
    let scheduler = services.scheduler.clone();
    let menu = TrayMenu::new(
        Arc::new(move || tell(&show, ())),
        Arc::new(move || {
            tracing::info!(target: TARGET, "check requested from the tray");
            scheduler.check_now();
        }),
        Arc::new(move || tell(&quit, "Quit in the tray menu")),
    );
    let icon = Arc::new(TrayIcon::new(menu, services.tray.clone()));
    if let Err(error) = icon.start() {
        tracing::error!(target: TARGET, %error, "no tray icon");
        return Tray::None;
    }
    let labelled = Arc::downgrade(&icon);
    services.settings.subscribe(Box::new(move |_| {
        if let Some(icon) = labelled.upgrade() {
            icon.relabel();
        }
    }));
    shutdown.add("tray", move || {
        icon.stop();
        Ok(())
    });
    Tray::Shown
}

fn tell<T>(window: &async_channel::Sender<T>, asked: T) {
    if window.try_send(asked).is_err() {
        tracing::debug!(target: TARGET, "the window has quit; the tray can't reach it");
    }
}

/// Hear the second launches, which ask for this copy's window.
fn listen(instance: &mut Instance, show: async_channel::Sender<()>) {
    let listened = instance.listen(move || {
        if show.try_send(()).is_err() {
            tracing::debug!(target: TARGET, "the window has quit; a second launch can't show it");
        }
    });
    if let Err(error) = listened {
        tracing::warn!(target: TARGET, %error, "second launches can't reach this copy");
    }
}

fn hold_instance(instance: Instance, shutdown: &Shutdown) {
    let held = Mutex::new(Some(instance));
    shutdown.add("instance lock", move || {
        if let Some(mut instance) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            instance.release();
        }
        Ok(())
    });
}

fn hold_running_mark(runner: Runner, shutdown: &Shutdown) {
    let held = Mutex::new(RunningMark::hold(runner));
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
