/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.668714
+ Revised: 	2026/12/20 11:59:39.722424
*/

//! What the gallery's pages share: how one is laid out, and the looks its baselines are taken in.

use bounty_board_ui_shared::{
    controls::{ScrollArea, section_title},
    harness::{App as Harness, Appearance},
    style::{column, row},
};
use gpui::{App, Div, IntoElement, ParentElement, ScrollHandle, Styled, px};

/// A page that scrolls, its `parts` one under the other.
pub fn page(scroll: &ScrollHandle, parts: Vec<Div>) -> Div {
    let parts = column().gap(px(14.0)).p(px(16.0)).children(parts);
    column()
        .size_full()
        .child(ScrollArea::new("page", scroll).child(parts))
}

/// Some specimens under a title; they go to another line where there is no room.
pub fn specimens(title: &str, cx: &App) -> Div {
    column().gap_2().child(section_title(title, cx))
}

/// A line of specimens.
pub fn line(parts: impl IntoIterator<Item = gpui::AnyElement>) -> Div {
    row().flex_wrap().gap_2().children(parts)
}

/// Shorthand for a line's parts.
pub fn any(part: impl IntoElement) -> gpui::AnyElement {
    part.into_any_element()
}

/// Compare what `app` shows with the baseline `gallery_<name>`, the pointer out of the way: what it is over looks
/// another way, and may or may not say its hint.
fn assert_look(app: &Harness, name: &str) {
    const FOLDER: &str = env!("CARGO_MANIFEST_DIR");
    let [width, height] = app.state().size();
    app.hover_at((width - 24.0, height - 4.0));
    app.assert_looks(FOLDER, &format!("gallery_{name}"));
}

/// How a page is looked at: the look's name, the light, the language and the width.
type Look = (&'static str, Appearance, &'static str, f32);

const WIDE: f32 = 1180.0;
const NARROW: f32 = 760.0;
const ENGLISH: [Look; 4] = [
    ("dark", Appearance::Dark, "en", WIDE),
    ("light", Appearance::Light, "en", WIDE),
    ("narrow_dark", Appearance::Dark, "en", NARROW),
    ("narrow_light", Appearance::Light, "en", NARROW),
];
const SPANISH: Look = ("narrow_spanish", Appearance::Dark, "es", NARROW);

fn look_so(app: &Harness, (_, appearance, language, width): Look) {
    app.resize(width, 820.0);
    app.look("gruvbox", appearance, language);
}

/// Compare what `app` shows with its baselines, `state` naming what that is: dark and light, at the usual width and
/// the least one, and in Spanish, the language with the longest words, at the least one. The window is left wide, in
/// the light and in English.
pub fn assert_every_look(app: &Harness, state: &str) {
    assert_every_look_once(app, state, |_| {});
}

/// [`assert_every_look`] of a state whose words are kept from when it came about: `again` brings it about once the
/// window speaks Spanish.
pub fn assert_every_look_once(app: &Harness, state: &str, again: impl Fn(&Harness)) {
    for look in ENGLISH {
        look_so(app, look);
        assert_look(app, &format!("{state}_{}", look.0));
    }
    look_so(app, SPANISH);
    again(app);
    assert_look(app, &format!("{state}_{}", SPANISH.0));
    look_so(app, ENGLISH[1]);
}
