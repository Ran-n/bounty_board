/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.797755
+ Revised: 	2026/12/21 09:00:32.715583
*/

//! Opening the window: where it was left, while that is still on a screen, and the [`Workspace`] in it.

const TARGET: &str = "bounty_board::window";

use crate::{
    LaunchOptions, Opening, Stop, TITLE,
    session_end::{self, Leave},
    workspace::{Setup, Tray, Workspace},
};
use bounty_board_core::APP_USER_MODEL_ID;
use bounty_board_settings::{Frame, LEAST_HEIGHT, LEAST_WIDTH, view_state::WindowPlacement};
use bounty_board_ui_shared::{install, pictures::read_with, root};
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, IntoElement, Pixels, Render,
    TitlebarOptions, Window, WindowBounds, WindowOptions, point, px, size,
};
use std::sync::Arc;

/// The window's root: the workspace, with the messages over it.
struct Root(Entity<Workspace>);

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        root(self.0.clone(), window, cx)
    }
}

/// The open window and what it shows.
#[derive(Clone)]
pub struct Opened {
    pub window: AnyWindowHandle,
    pub workspace: Entity<Workspace>,
    pub hidden: bool,
}

/// Whether the window starts out of sight: asked for, with a tray icon to bring it back from, and licensed.
fn starts_hidden(options: LaunchOptions, setup: &Setup) -> bool {
    if options.opening != Opening::InTray {
        return false;
    }
    if setup.tray != Tray::Shown {
        tracing::warn!(target: TARGET, "started for the tray, but there is no tray icon: showing the window");
        return false;
    }
    let licensed = setup.services.data.licensed();
    if !licensed {
        tracing::info!(target: TARGET, "started for the tray, but not licensed: showing the licence screen");
    }
    licensed
}

/// What ends with the window, and how it is told to go.
pub struct Ending {
    pub stop: Stop,
    pub quit: async_channel::Sender<&'static str>,
}

pub fn open(
    options: LaunchOptions,
    setup: Setup,
    ending: Ending,
    cx: &mut App,
) -> Result<Opened, String> {
    install(cx);
    read_with(Arc::clone(&setup.services.pictures), cx);
    let hidden = starts_hidden(options, &setup);
    let placement = setup
        .services
        .settings
        .current()
        .view
        .window
        .on(&screens(cx));
    let in_sight = !hidden;
    let window_options = WindowOptions {
        focus: options.runner.takes_focus() && in_sight,
        show: in_sight,
        ..window_options(&placement, cx)
    };
    let mut workspace = None;
    let opened = cx.open_window(window_options, |window, cx| {
        let view = cx.new(|cx| Workspace::new(setup, placement, window, cx));
        workspace = Some(view.clone());
        cx.new(|_| Root(view))
    });
    let window: AnyWindowHandle = opened.map_err(|error| format!("{error:#}"))?.into();
    let workspace = workspace.ok_or("the window was made without its view")?;
    if hidden {
        workspace.update(cx, |workspace, _| workspace.opened_out_of_sight());
    }
    let licensed = workspace.read(cx).licensed();
    tracing::info!(target: TARGET, hidden, licensed, "window ready");
    let opened = Opened {
        window,
        workspace,
        hidden,
    };
    watch_session(&opened, ending, cx);
    #[cfg(feature = "test-driver")]
    if options.runner == crate::Runner::TestDriver {
        crate::workspace::driven::attach(&opened, cx);
    }
    Ok(opened)
}

/// The window's place, least size, title and app ID, `placement` where it opens.
fn window_options(placement: &WindowPlacement, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(opening_bounds(placement, cx)),
        window_min_size: Some(size(pixels(LEAST_WIDTH), pixels(LEAST_HEIGHT))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..Default::default()
        }),
        app_id: Some(APP_USER_MODEL_ID.into()),
        ..Default::default()
    }
}

/// The session's end saves what the window remembers before the shutdown steps run: Windows ends the process as soon
/// as it is answered, so no other way out will.
fn watch_session(opened: &Opened, ending: Ending, cx: &mut App) {
    let leave = leaving(opened.clone(), cx);
    let watched = opened.window.update(cx, |_, window, _| {
        session_end::watch(window, leave, ending);
    });
    if let Err(error) = watched {
        tracing::error!(target: "bounty_board::exit", "the session's end is not watched: {error:#}");
    }
}

/// Saves what the window remembers, and what is being typed in it, before it returns.
pub fn leaving(opened: Opened, cx: &App) -> Leave {
    let Opened {
        window, workspace, ..
    } = opened;
    let mut later = cx.to_async();
    Box::new(move || {
        let left = later.update_window(window, |_, _, cx| {
            workspace.update(cx, |workspace, cx| workspace.leave(cx));
        });
        if let Err(error) = left {
            tracing::warn!(target: "bounty_board::exit", "the window state was not saved: {error:#}");
        }
    })
}

/// Every connected screen, each measured in its own scale, as the window's position is. None (logged) when Windows
/// lists none.
pub fn screens(cx: &App) -> Vec<Frame> {
    let displays = cx.displays();
    listed(displays.iter().map(|display| frame(display.bounds())))
}

fn listed(screens: impl Iterator<Item = Frame>) -> Vec<Frame> {
    let screens: Vec<Frame> = screens.collect();
    if screens.is_empty() {
        tracing::warn!(target: TARGET, "could not list the monitors");
    }
    screens
}

fn frame(bounds: Bounds<Pixels>) -> Frame {
    Frame {
        left: f32::from(bounds.origin.x).into(),
        top: f32::from(bounds.origin.y).into(),
        width: f32::from(bounds.size.width).into(),
        height: f32::from(bounds.size.height).into(),
    }
}

/// The remembered place, or the middle of the main screen when there is none.
fn opening_bounds(placement: &WindowPlacement, cx: &App) -> WindowBounds {
    let (width, height) = placement.opening_size();
    let size = size(pixels(width), pixels(height));
    let bounds = match placement.position() {
        Some((left, top)) => Bounds::new(point(pixels(left), pixels(top)), size),
        None => Bounds::centered(None, size, cx),
    };
    if placement.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a window's place is far inside what an f32 holds exactly"
)]
fn pixels(value: f64) -> Pixels {
    px(value as f32)
}

#[cfg(test)]
mod tests {
    use super::listed;
    use bounty_board_core::log_capture::logs_at;

    #[test]
    fn test_windows_listing_no_monitor_is_a_warning_and_an_empty_list() {
        let (screens, log) = logs_at(tracing::Level::WARN, || listed(std::iter::empty()));
        assert_eq!(screens, []);
        assert!(log.contains("could not list the monitors"), "{log}");
    }
}
