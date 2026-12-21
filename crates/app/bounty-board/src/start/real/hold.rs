/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.585918
+ Revised: 	2026/12/21 15:35:04.426815
*/

//! What the app holds until it quits, and the shutdown step that lets each go: the tray icon, second launches'
//! listener, the instance lock and the installer's mark.

use super::pc::Mark;
use crate::{
    composition::{self, Services},
    instance::Instance,
    shutdown::Shutdown,
    start::{Holding, Wires},
};
use bounty_board_ui_workspace::Tray;
use bounty_board_windows::tray::{TrayIcon, TrayMenu};
use std::sync::{Arc, Mutex, PoisonError};

const TARGET: &str = "bounty_board::startup";

/// What a person's or a driven run holds until it quits ([`crate::start::hold_in_order`]).
pub struct Held<'a> {
    pub services: &'a Services,
    pub instance: Option<Instance>,
    pub mark: Option<Mark>,
}

impl Holding for Held<'_> {
    fn tray(&mut self, wires: &Wires) -> Tray {
        tray(self.services, wires)
    }
    fn services(&mut self, shutdown: &Shutdown) {
        composition::hold(self.services, shutdown);
    }
    fn instance_lock(&mut self, shutdown: &Shutdown) {
        instance(self.instance.take(), shutdown);
    }
    fn running_mark(&mut self, shutdown: &Shutdown) {
        mark(self.mark.take(), shutdown);
    }
}

/// Show the tray icon, whose menu opens the window, checks and quits. Without it the window can't be hidden.
pub fn tray(services: &Services, wires: &Wires) -> Tray {
    let (show, quit) = (wires.show_sender.clone(), wires.quit_sender.clone());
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
    wires.shutdown.add("tray", move || {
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
pub fn listen(instance: &mut Instance, show: async_channel::Sender<()>) {
    let listened = instance.listen(move || {
        if show.try_send(()).is_err() {
            tracing::debug!(target: TARGET, "the window has quit; a second launch can't show it");
        }
    });
    if let Err(error) = listened {
        tracing::warn!(target: TARGET, %error, "second launches can't reach this copy");
    }
}

/// Let the instance lock go at the shutdown.
pub fn instance(instance: Option<Instance>, shutdown: &Shutdown) {
    let held = Mutex::new(instance);
    shutdown.add("instance lock", move || {
        if let Some(mut instance) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            instance.release();
        }
        Ok(())
    });
}

/// Let the installer's mark go at the shutdown, last.
pub fn mark(mark: Option<Mark>, shutdown: &Shutdown) {
    let held = Mutex::new(mark);
    shutdown.add("running mark", move || {
        if let Some(mark) = held.lock().unwrap_or_else(PoisonError::into_inner).take() {
            mark.release();
        }
        Ok(())
    });
}
