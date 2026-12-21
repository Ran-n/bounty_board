/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.533304
+ Revised: 	2026/12/21 09:00:27.759499
*/

//! The settings file, as it fails: with [`Twist::RefusedSaves`] every change is refused once the test puts
//! [`REFUSE_SAVES`] in the data folder (or panics, when the file says `panic`), and with [`Twist::BrokenStep`] its last
//! step of the shutdown fails after it has written the file.

use super::Twist;
use bounty_board_settings::{
    FailureListener, Listener, LoadProblem, Settings, SettingsLocked, SettingsRepository,
};
use std::{path::PathBuf, sync::Arc};

/// With [`Twist::RefusedSaves`], the settings are no longer saved once this file is in the data folder.
pub const REFUSE_SAVES: &str = "refuse_saves";

/// `settings`, failing as `twists` say.
pub fn failing(
    settings: Arc<dyn SettingsRepository>,
    folder: PathBuf,
    twists: &[Twist],
) -> Arc<dyn SettingsRepository> {
    let refuses = twists.contains(&Twist::RefusedSaves);
    let breaks = twists.contains(&Twist::BrokenStep);
    if !refuses && !breaks {
        return settings;
    }
    Arc::new(Failing {
        inner: settings,
        flag: refuses.then(|| folder.join(REFUSE_SAVES)),
        broken_close: breaks,
    })
}

struct Failing {
    inner: Arc<dyn SettingsRepository>,
    flag: Option<PathBuf>,
    broken_close: bool,
}

impl SettingsRepository for Failing {
    fn current(&self) -> Arc<Settings> {
        self.inner.current()
    }

    fn load_problem(&self) -> Option<LoadProblem> {
        self.inner.load_problem()
    }

    fn update(
        &self,
        change: &mut dyn FnMut(&mut Settings),
    ) -> Result<Arc<Settings>, SettingsLocked> {
        let refused = self
            .flag
            .as_ref()
            .and_then(|flag| std::fs::read_to_string(flag).ok());
        match refused.as_deref() {
            None => self.inner.update(change),
            Some("panic") => panic!("a bug in the settings"),
            Some(_) => Err(SettingsLocked),
        }
    }

    fn subscribe(&self, listener: Listener) {
        self.inner.subscribe(listener);
    }

    fn subscribe_write_failed(&self, listener: FailureListener) {
        self.inner.subscribe_write_failed(listener);
    }

    fn close(&self) {
        self.inner.close();
        if self.broken_close {
            panic!("the settings writer is stuck");
        }
    }
}
