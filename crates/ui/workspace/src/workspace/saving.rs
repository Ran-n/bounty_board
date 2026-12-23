/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:39.070994
+ Revised: 	2026/12/22 12:14:02.836945
*/

//! What the window remembers, and putting it away: hidden to the tray, or closed.

use super::{TARGET, Tray, Workspace};
use crate::placing::whole_of;
use crate::visibility::Put;
use bounty_board_core::panics::panic_text;
use bounty_board_settings::{Fills, Frame, Settings};
use bounty_board_ui_shared::fields::finish_editing;
use gpui::{App, Context, Window, WindowBounds};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Whether the window may close now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MayClose {
    Yes,
    /// It was hidden instead.
    No,
}

impl Workspace {
    /// Follow the window itself: its place, the system's look, its keys, and the cross that closes it.
    pub(super) fn watch_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.opened_at = Some(self.frame_of(window));
        let placed = cx.observe_window_bounds(window, |workspace, window, _| {
            workspace.track(window);
        });
        let looked = cx.observe_window_appearance(window, |workspace, window, cx| {
            workspace.follow_system(window, cx);
        });
        let keys = cx.observe_keystrokes(|workspace, event, _, cx| {
            workspace.hear_key(&event.keystroke, cx);
        });
        self.heard.extend([placed, looked, keys]);
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let may = workspace.update(cx, |workspace, cx| workspace.close(window, cx));
            match may {
                Ok(MayClose::Yes) => {
                    // The app quits, the way the tray's Quit does, and that closes the window. Closed by the system,
                    // gpui would let go of a window Windows had already destroyed, and fail to destroy it again.
                    tracing::info!(target: TARGET, reason = "the window was closed", "Bounty Board is quitting");
                    cx.quit();
                    false
                }
                Ok(MayClose::No) => false,
                Err(_) => true, // nothing is left in it to save
            }
        });
    }

    /// Remember where the window is now. Until it was moved or resized, what was remembered stays: the system's choice
    /// of a position, or the place gpui couldn't open it at (`placing`); and while it is minimized it has no place of
    /// its own, so what it goes back to stays as it was.
    fn track(&mut self, window: &Window) {
        if (self.asks.is_minimized)(window) {
            return;
        }
        let (frame, fills) = self.frame_of(window);
        if self.opened_at == Some((frame, fills)) {
            return;
        }
        self.opened_at = None; // moved once, every place it takes is its own
        self.placement.track(&frame, fills);
    }

    /// The whole window's normal place, its frame included, also while it fills the screen.
    fn frame_of(&self, window: &Window) -> (Frame, Fills) {
        let (bounds, fills) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) | WindowBounds::Fullscreen(bounds) => {
                (bounds, Fills::Nothing)
            }
            WindowBounds::Maximized(bounds) => (bounds, Fills::Screen),
        };
        (whole_of(bounds, &(self.asks.border)(window)), fills)
    }

    /// The window's cross was clicked.
    fn close(&mut self, window: &Window, cx: &mut Context<Self>) -> MayClose {
        let hides = self.tray == Tray::Shown && self.services.settings.current().close_to_tray;
        if !hides {
            finish_editing(cx); // while there is still a window to hear it in
            return MayClose::Yes;
        }
        tracing::info!(target: TARGET, "window closed: still running in the tray");
        self.hide(window, cx);
        MayClose::No
    }

    /// Put the window away into the tray; the app keeps running and alerting. Not once it is quitting.
    pub(crate) fn hide(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.leaving {
            tracing::debug!(target: TARGET, "hide skipped: the window is quitting");
            return;
        }
        self.persist(cx);
        (self.asks.put)(window, Put::Away);
        tracing::info!(target: TARGET, "window hidden to the tray");
    }

    /// Show the window again, wherever it was put, and in front of the others when a person asked for it (the tray's
    /// Open, a second launch). Not once it is quitting.
    pub(crate) fn bring_back(&mut self, window: &mut Window) {
        if self.leaving {
            tracing::debug!(target: TARGET, "show skipped: the window is quitting");
            return;
        }
        (self.asks.put)(window, Put::Back);
        if self.runner.takes_focus() {
            window.activate_window();
        }
        self.never_shown = false;
    }

    /// Show the window without taking the keyboard (the licence no longer holds). One opened out of sight and never
    /// shown since is put where it was left only by gpui's activation, so a person's is brought to the front then
    /// (design-decisions.md, "A licence revoked before the window was ever shown brings it to the front").
    pub(super) fn uncover(&mut self, window: &mut Window) {
        if self.never_shown {
            self.bring_back(window);
        } else {
            (self.asks.put)(window, Put::Back);
        }
    }

    /// The window was opened out of sight.
    pub(crate) fn opened_out_of_sight(&mut self) {
        self.never_shown = true;
    }

    /// The app is quitting: what the window remembers is saved, and nothing more is shown. Once, whichever way out
    /// comes first.
    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        if self.leaving {
            return;
        }
        self.leaving = true;
        self.persist(cx);
    }

    /// Save what is being typed, then where the window is, the open tab and every tab's filters. gpui tells the tabs
    /// that the field was left once this update is over, so the rest is written down after that, in the same go:
    /// by the time the outermost update returns, all of it is saved.
    pub(super) fn persist(&self, cx: &mut Context<Self>) {
        finish_editing(cx);
        let workspace = cx.entity();
        cx.defer(move |cx| workspace.read(cx).write_down(cx));
    }

    /// Save where the window is, the open tab and every tab's filters, in one write. A failure is logged and stops
    /// nothing: the window still hides, the app still quits.
    fn write_down(&self, cx: &App) {
        let mut change = |settings: &mut Settings| {
            settings.view.window = self.placement.clone();
            let Some(parts) = &self.parts else {
                return;
            };
            self.open.key().clone_into(&mut settings.view.tab);
            for tab in &parts.tabs {
                tab.save_into(&mut settings.view, cx);
            }
        };
        let saved = catch_unwind(AssertUnwindSafe(|| {
            self.services.settings.update(&mut change)
        }));
        match saved {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => {
                tracing::error!(target: TARGET, "could not save the window state: {error}");
            }
            Err(panic) => {
                let bug = panic_text(&*panic);
                tracing::error!(target: TARGET, "could not save the window state: {bug}");
            }
        }
    }
}
