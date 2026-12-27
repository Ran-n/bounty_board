/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.736000
+ Revised: 	2026/12/27 12:16:07.051480
*/

//! A [`World`] that writes down each step a start takes, and the shutdown steps it adds, with the twists a test asks
//! for (Python's `_Recorder` of `tests/test_main.py`).

use crate::{
    composition::{self, Starting},
    failure::Failure,
    shutdown::Shutdown,
    start::{Holding, Wires, World, hold_in_order},
};
use bounty_board_core::store::StoreError;
use bounty_board_ui_workspace::Tray;
use std::{
    ffi::OsString,
    io,
    sync::{Arc, Mutex, PoisonError},
};

/// What goes another way in a recorded start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twist {
    /// Another copy holds the lock.
    SecondCopy,
    NoDataFolder,
    /// The use cases can't be put together.
    BuildFails,
    /// The window panics once it exists.
    WindowPanics,
    /// A quit arrives (`Ctrl+Break`) while the use cases are being put together.
    QuitWhileBuilding,
    /// A quit arrives as soon as quits are heard.
    QuitWhileListening,
    /// The window quits for this reason, the steps running as it does.
    QuitInWindow(&'static str),
    /// The window runs the shutdown steps itself before it ends, as the session's end does.
    WindowReleases,
    /// The tray's stop fails.
    StuckTray,
    /// The registry refuses the start-at-logon entry's sync (a policy on the Run key).
    LogonRefused,
    /// A bug while the use cases are put together.
    BuildPanics,
    /// A bug while what works behind the window starts.
    StartPanics,
}

type Calls = Arc<Mutex<Vec<&'static str>>>;

pub struct Recorder {
    twists: Vec<Twist>,
    calls: Calls,
    told: Vec<Failure>,
    waited: Vec<u32>,
    quit: Option<async_channel::Sender<&'static str>>,
}

impl Recorder {
    pub fn new(twists: &[Twist]) -> Self {
        Self {
            twists: twists.to_vec(),
            calls: Arc::default(),
            told: Vec::new(),
            waited: Vec::new(),
            quit: None,
        }
    }

    pub fn calls(&self) -> Vec<&'static str> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn told(&self) -> Vec<Failure> {
        self.told.clone()
    }

    pub fn waited(&self) -> Vec<u32> {
        self.waited.clone()
    }

    fn call(&self, step: &'static str) {
        record(&self.calls, step);
    }

    fn twisted(&self, twist: Twist) -> bool {
        self.twists.contains(&twist)
    }

    /// The reason the window quits for, when a test asked for one.
    fn quits_in_window(&self) -> Option<&'static str> {
        self.twists.iter().find_map(|twist| match twist {
            Twist::QuitInWindow(reason) => Some(*reason),
            _ => None,
        })
    }

    fn quit_now(&self, reason: &'static str) {
        if let Some(quit) = &self.quit {
            quit.try_send(reason).expect("the quit is queued");
        }
    }
}

fn record(calls: &Calls, step: &'static str) {
    calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(step);
}

/// A shutdown step that writes `step` down.
fn step(calls: &Calls, step: &'static str) -> impl FnOnce() -> Result<(), String> + Send + 'static {
    let calls = calls.clone();
    move || {
        record(&calls, step);
        Ok(())
    }
}

impl World for Recorder {
    fn open_log(&mut self) -> Result<(), Failure> {
        if self.twisted(Twist::NoDataFolder) {
            return Err(Failure::start(
                "Bounty Board can't start: its data folder can't be used (Access is denied)",
            ));
        }
        self.call("logging");
        Ok(())
    }

    fn install_crash_hooks(&mut self) {
        self.call("crash hooks");
    }

    fn write_header(&mut self) {
        self.call("header");
    }

    fn web_window(&mut self, mode: &'static str) -> i32 {
        self.call(if mode == "sign-in" {
            "sign-in window"
        } else {
            "page window"
        });
        0
    }

    fn replace(&mut self, arguments: &[OsString]) -> u8 {
        self.call("replace");
        u8::try_from(arguments.len()).unwrap_or(u8::MAX)
    }

    fn reopen(&mut self, arguments: &[OsString]) -> u8 {
        self.call("reopen");
        u8::try_from(arguments.len()).unwrap_or(u8::MAX)
    }

    fn wait_for_old(&mut self, pid: u32) {
        self.call("wait for the old copy");
        self.waited.push(pid);
    }

    fn take_lock(&mut self) -> Result<bool, Failure> {
        self.call("lock");
        Ok(!self.twisted(Twist::SecondCopy))
    }

    fn show_existing(&mut self) {
        self.call("show existing");
    }

    fn hold_mark(&mut self) {
        self.call("mark");
    }

    fn listen(&mut self, wires: &Wires) {
        self.call("listen");
        self.quit = Some(wires.quit_sender.clone());
        if self.twisted(Twist::QuitWhileListening) {
            self.quit_now("Ctrl+C");
        }
    }

    fn build(&mut self) -> Result<(), Failure> {
        self.call("build");
        if self.twisted(Twist::QuitWhileBuilding) {
            self.quit_now("Ctrl+Break");
        }
        assert!(!self.twisted(Twist::BuildPanics), "a bug while building");
        if self.twisted(Twist::BuildFails) {
            return Err(Failure::start("database is locked"));
        }
        Ok(())
    }

    fn settle(&mut self) {
        self.call("settle");
    }

    fn hold(&mut self, wires: &Wires) -> Tray {
        let mut held = Held {
            calls: self.calls.clone(),
            stuck_tray: self.twisted(Twist::StuckTray),
        };
        hold_in_order(&mut held, wires)
    }

    fn start(&mut self) -> Result<(), Failure> {
        assert!(!self.twisted(Twist::StartPanics), "a bug while starting");
        let parts = Parts {
            calls: self.calls.clone(),
            logon_refused: self.twisted(Twist::LogonRefused),
        };
        composition::start(&parts).map_err(|error| Failure::start(error.to_string()))
    }

    fn window(&mut self, wires: Wires, _tray: Tray) -> Result<(), Failure> {
        self.call("window");
        if let Some(reason) = self.quits_in_window() {
            wires.shutdown.run(reason, std::time::Duration::ZERO);
        }
        if self.twisted(Twist::WindowReleases) {
            self.call("released by the window");
            wires
                .shutdown
                .run("the session ended", std::time::Duration::ZERO);
        }
        assert!(!self.twisted(Twist::WindowPanics), "no display");
        Ok(())
    }

    fn release(&mut self) {
        self.call("release");
    }

    fn tell(&mut self, failure: &Failure) {
        self.told.push(failure.clone());
    }
}

/// What a recorded start holds, through the app's own order ([`hold_in_order`]).
struct Held {
    calls: Calls,
    stuck_tray: bool,
}

impl Holding for Held {
    fn tray(&mut self, wires: &Wires) -> Tray {
        record(&self.calls, "tray");
        if self.stuck_tray {
            wires
                .shutdown
                .add("tray", || Err("tray thread is gone".to_owned()));
        } else {
            wires.shutdown.add("tray", step(&self.calls, "tray stop"));
        }
        Tray::Shown
    }
    fn services(&mut self, shutdown: &Shutdown) {
        shutdown.add("services", step(&self.calls, "close"));
    }
    fn instance_lock(&mut self, shutdown: &Shutdown) {
        shutdown.add("instance lock", step(&self.calls, "release"));
    }
    fn running_mark(&mut self, shutdown: &Shutdown) {
        shutdown.add("running mark", step(&self.calls, "mark release"));
    }
}

/// What a recorded start starts, through the app's own order ([`composition::start`]).
struct Parts {
    calls: Calls,
    logon_refused: bool,
}

impl Starting for Parts {
    fn sync_logon(&self) -> io::Result<()> {
        record(&self.calls, "sync logon");
        if self.logon_refused {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Access is denied",
            ));
        }
        Ok(())
    }
    fn start_update_watch(&self) -> io::Result<()> {
        record(&self.calls, "update watch start");
        Ok(())
    }
    fn start_scheduler(&self) -> Result<(), StoreError> {
        record(&self.calls, "scheduler start");
        Ok(())
    }
    fn start_auto_entries(&self) -> io::Result<()> {
        record(&self.calls, "auto entries start");
        Ok(())
    }
    fn start_licence_checks(&self) -> io::Result<()> {
        record(&self.calls, "licence checks start");
        Ok(())
    }
}
