/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.797755
+ Revised: 	2026/12/16 01:19:58.953373
*/

//! The window and what it draws: the page in the theme's colours, with the app's name until the tabs arrive.

use crate::{LaunchOptions, Stop, TITLE, session_end, test_window};
use bounty_board_core::APP_USER_MODEL_ID;
use bounty_board_ui_shared::theme::{self, Brightness, Palette};
use gpui::{
    App, AppContext, Bounds, Context, Hsla, IntoElement, ParentElement, Render, Styled,
    TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowOptions, div, px, size,
};

/// The size the window opens at the first time (`WindowPlacement` in the Python app).
const OPENING_WIDTH: f32 = 1180.0;
const OPENING_HEIGHT: f32 = 820.0;
/// The smallest the window may be made (`MIN_WIDTH`, `MIN_HEIGHT` in the Python app).
const LEAST_WIDTH: f32 = 760.0;
const LEAST_HEIGHT: f32 = 520.0;

pub struct Workspace {
    forced: Option<Brightness>,
}

pub fn open(
    options: LaunchOptions,
    stop: Stop,
    quit: async_channel::Sender<&'static str>,
    cx: &mut App,
) -> Result<gpui::AnyWindowHandle, String> {
    let bounds = Bounds::centered(None, size(px(OPENING_WIDTH), px(OPENING_HEIGHT)), cx);
    let window_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(LEAST_WIDTH), px(LEAST_HEIGHT))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..Default::default()
        }),
        app_id: Some(APP_USER_MODEL_ID.into()),
        focus: test_window::takes_focus(options.runner),
        ..Default::default()
    };
    let handle = cx.open_window(window_options, move |window, cx| {
        session_end::watch(window, stop, quit);
        cx.new(|cx| {
            cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                .detach();
            Workspace {
                forced: options.appearance,
            }
        })
    });
    handle.map(Into::into).map_err(|error| format!("{error:#}"))
}

/// Whether the system shows windows dark or light, as the window sees it.
fn system_brightness(appearance: WindowAppearance) -> Brightness {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Brightness::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Brightness::Dark,
    }
}

impl Workspace {
    fn palette(&self, window: &Window) -> &'static Palette {
        let brightness = self
            .forced
            .unwrap_or_else(|| system_brightness(window.appearance()));
        let default = theme::get(theme::DEFAULT_THEME);
        match default.resolve(brightness) {
            Ok(palette) => palette,
            Err(error) => {
                tracing::error!(target: "bounty_board::window", %error, "the default theme can't be drawn");
                &theme::catalogue::GRUVBOX_DARK
            }
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette(window);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(Hsla::from(palette.bg))
            .text_color(Hsla::from(palette.fg_dim))
            .text_xl()
            .child(TITLE)
    }
}
