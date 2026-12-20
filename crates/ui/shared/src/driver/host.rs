/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.954501
+ Revised: 	2026/12/20 02:48:22.896084
*/

//! One page in a cloaked, driven window of its own, for the tests of the crate that draws it: no app, no database,
//! the page on the model crates' fakes.
//!
//! A test binary starts itself again for it ([`crate::harness::App::page`]), running only the `#[ignore]`d test
//! that calls [`serve`]; the window is the real one, on a real message loop, in a process of its own.

use super::{Inspect, TARGET, attach, given, hide_if_asked};
use crate::{Runner, TITLE, install, root};
use gpui::{
    App, AppContext, Application, Bounds, Context, Entity, IntoElement, Render, TitlebarOptions,
    Window, WindowBounds, WindowOptions, px, size,
};

/// Names the page a test binary is to serve; unset, [`serve`] does nothing.
pub const PAGE_ENV: &str = "BOUNTY_BOARD_TEST_PAGE";

/// What the page is drawn in: the registry starts each frame anew with this view, drawn before any other.
struct Root<V>(Entity<V>);

impl<V: Render> Render for Root<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        root(self.0.clone(), window, cx)
    }
}

/// Serve the page `name` until the tests close its window; does nothing unless [`PAGE_ENV`] asks for it, so
/// `cargo test -- --ignored` doesn't wait on a window nobody drives.
pub fn serve<V: Render + Inspect>(
    name: &str,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    if std::env::var(PAGE_ENV).as_deref() != Ok(name) {
        return;
    }
    // The page has no log file: what it logs goes where a failed test shows it.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    hide_if_asked(Runner::TestDriver);
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        install(cx);
        given::start(cx);
        bounty_board_i18n::choose("en"); // whatever this PC speaks
        if let Err(error) = open(build, cx) {
            tracing::error!(target: TARGET, "the page's window could not be opened: {error:#}");
            cx.quit();
        }
    });
}

fn open<V: Render + Inspect>(
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    cx: &mut App,
) -> gpui::Result<()> {
    let bounds = Bounds::centered(None, size(px(1180.0), px(820.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..Default::default()
        }),
        focus: Runner::TestDriver.takes_focus(),
        ..Default::default()
    };
    let handle = cx.open_window(options, |window, cx| {
        let page = cx.new(|cx| build(window, cx));
        cx.new(|_| Root(page))
    })?;
    let page = handle.read(cx)?.0.clone();
    attach(
        handle.into(),
        move |window, cx| page.read(cx).inspect(window, cx),
        cx,
    );
    Ok(())
}
