/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 22:20:45.836030
+ Revised: 	2026/12/20 22:20:45.836030
*/

//! What the window's own frame reads of the model, and how it hears that a key typed on the licence screen activated
//! the app: the licence's daily check tells its listeners, an activation only the screen that asked for it.

use crate::composition::{Services, Uow};
use bounty_board_check::{Activity, CheckLog};
use bounty_board_core::store::StoreError;
use bounty_board_ui_workspace::{FromModel, ShellData, Told};
use std::sync::{Arc, Mutex, PoisonError};

/// Who is told when the licence screen activated the app.
#[derive(Clone, Default)]
pub struct Unlocked(Arc<Mutex<Vec<Told>>>);

impl Unlocked {
    fn listen(&self, told: Told) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(told);
    }

    /// The app is licensed now.
    pub fn tell(&self) {
        let listeners = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        listeners.iter().for_each(|told| told());
    }
}

/// The frame's model, with the licence screen's activations among the licence's news.
struct Shell {
    model: FromModel<Uow>,
    unlocked: Unlocked,
}

/// The part of `services` the window's own frame uses.
pub fn frame(services: &Services, unlocked: &Unlocked) -> bounty_board_ui_workspace::Services {
    let model = FromModel {
        board: services.board.clone(),
        scheduler: services.scheduler.clone(),
        auto_entries: services.auto_entries.clone(),
        installs: services.installs.clone(),
        licence: services.licence.clone(),
        licence_checks: services.licence_checks.clone(),
    };
    let shell = Shell {
        model,
        unlocked: unlocked.clone(),
    };
    bounty_board_ui_workspace::Services {
        data: Arc::new(shell),
        settings: services.settings.clone(),
        browsers: services.browsers.clone(),
        pictures: services.unsaved_pictures.clone(),
    }
}

impl ShellData for Shell {
    fn activity(&self) -> Activity {
        self.model.activity()
    }

    fn log(&self) -> Result<CheckLog, StoreError> {
        self.model.log()
    }

    fn check_now(&self) {
        self.model.check_now();
    }

    fn licensed(&self) -> bool {
        self.model.licensed()
    }

    fn resume(&self) {
        self.model.resume();
    }

    fn on_change(&self, told: Told) {
        self.model.on_change(told);
    }

    fn on_licence(&self, told: Told) {
        self.model.on_licence(Arc::clone(&told));
        self.unlocked.listen(told);
    }
}
