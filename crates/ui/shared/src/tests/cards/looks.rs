/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:32.392641
+ Revised: 	2026/12/20 15:29:32.392641
*/

//! The looks the cards' pictures are taken in.

use crate::harness::{App, Appearance};

pub const WIDE: f32 = 1180.0;
pub const NARROW: f32 = 760.0;
const TALL: f32 = 820.0;

/// Compare what `app` shows with the baseline `cards_<name>`, the pointer out of the way: what it is over looks another
/// way, and may or may not say its hint.
pub fn assert_look(app: &App, name: &str) {
    let [width, height] = app.state().size();
    app.hover_at((width - 24.0, height - 4.0));
    app.assert_looks(env!("CARGO_MANIFEST_DIR"), &format!("cards_{name}"));
}

/// The message `act` is told with, alone and in the window's language: one told before it spoke another is dismissed.
pub fn tell_again(app: &App, act: impl Fn(&App)) {
    let state = app.state();
    for old in state
        .names()
        .iter()
        .filter(|name| name.starts_with("message-"))
    {
        app.click(old);
        app.wait_for("the message to go", |state| state.whole(old).is_none());
    }
    act(app);
    app.wait_for("the message", |state| state.messages().len() == 1);
}

/// Compare what `app` shows with its baselines, `state` naming what that is: dark and light, at the usual width and the
/// least one, and in Spanish, the language with the longest words, at the least one. The window is left wide, in the
/// light and in English.
pub fn assert_every_look(app: &App, state: &str) {
    assert_every_look_after(app, state, |_| {});
}

/// [`assert_every_look`], with `settle` run once each look is on: what is scrolled moves with the width.
pub fn assert_every_look_after(app: &App, state: &str, settle: impl Fn(&App)) {
    for (look, appearance, language, width) in [
        ("dark", Appearance::Dark, "en", WIDE),
        ("light", Appearance::Light, "en", WIDE),
        ("narrow_dark", Appearance::Dark, "en", NARROW),
        ("narrow_light", Appearance::Light, "en", NARROW),
        ("narrow_spanish", Appearance::Dark, "es", NARROW),
    ] {
        app.resize(width, TALL);
        app.look("gruvbox", appearance, language);
        settle(app);
        assert_look(app, &format!("{state}_{look}"));
    }
    app.resize(WIDE, TALL);
    app.look("gruvbox", Appearance::Light, "en");
}
