/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:03:39.070994
+ Revised: 	2026/12/20 13:58:34.230575
*/

//! What the window remembers, and putting it away: hidden to the tray, or closed.

use super::{TARGET, Tray, Workspace};
use crate::visibility;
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
        self.opened_at = Some(frame_of(window).0);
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
            may.map_or(true, |may| may == MayClose::Yes)
        });
    }

    /// Remember where the window is now. Until it was moved or resized its position stays the system's to choose; and
    /// while it is minimized it has no place of its own, so what it goes back to stays as it was.
    fn track(&mut self, window: &Window) {
        if (self.is_minimized)(window) {
            return;
        }
        let (frame, fills) = frame_of(window);
        let untouched = self.opened_at == Some(frame) && fills == Fills::Nothing;
        if untouched && self.placement.position().is_none() {
            return;
        }
        self.placement.track(&frame, fills);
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

    /// Put the window away into the tray; the app keeps running and alerting.
    pub(crate) fn hide(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.persist(cx);
        visibility::hide(window);
        tracing::info!(target: TARGET, "window hidden to the tray");
    }

    /// Show the window again, wherever it was put.
    pub(crate) fn bring_back(&self, window: &Window) {
        visibility::show(window);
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

/// The window's normal place, also while it fills the screen.
fn frame_of(window: &Window) -> (Frame, Fills) {
    let (bounds, fills) = match window.window_bounds() {
        WindowBounds::Windowed(bounds) | WindowBounds::Fullscreen(bounds) => {
            (bounds, Fills::Nothing)
        }
        WindowBounds::Maximized(bounds) => (bounds, Fills::Screen),
    };
    let frame = Frame {
        left: f32::from(bounds.origin.x).into(),
        top: f32::from(bounds.origin.y).into(),
        width: f32::from(bounds.size.width).into(),
        height: f32::from(bounds.size.height).into(),
    };
    (frame, fills)
}
