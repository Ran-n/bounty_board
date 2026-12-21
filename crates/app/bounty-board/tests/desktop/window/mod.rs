/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.952457
+ Revised: 	2026/12/21 09:00:29.998689
*/

//! The window as a whole on the demo world: every way it closes, hides and comes back, what it saves on the way, a start
//! for the tray, the first start after an update, and a restart with every tab's filters. The ported cases of
//! `tests/ui/test_app.py` (`DesktopApp`) that need a real window, of `tests/desktop/test_persistence.py` and
//! `tests/desktop/test_shell.py`.

mod licence;
mod quitting;
mod restarting;
mod shell;

use crate::{app, saved};
use bounty_board::demo::TWISTS_ENV;
use bounty_board_ui_shared::harness::{App, Key, Launch};

/// The app with the real tray icon (`Twist::Tray`) and any other twists, a comma before each.
fn with_tray(more: &str) -> Launch {
    app().environment(TWISTS_ENV, format!("tray{more}"))
}

/// `text` typed in the Tournaments search, not yet sent with Enter: only leaving the field or quitting saves it.
fn typed_in_the_search(app: &App, text: &str) {
    app.click("tab-regionals");
    app.wait_for("Tournaments", |state| state.page()["tab"] == "regionals");
    app.click("tournaments-search");
    app.wait_for("the keyboard in the search box", |state| {
        state.page()["shown"]["filters"]["searching"] == true
    });
    app.shortcut("end");
    app.type_text(text);
    app.wait_for("the search typed", |state| {
        state.page()["shown"]["filters"]["query"] == text
    });
    assert_ne!(
        saved(app.home())["view"]["regionals"]["query"],
        text,
        "not saved yet"
    );
}

/// `text` typed in the Tournaments search and sent with Enter.
fn searched(app: &App, text: &str) {
    typed_in_the_search(app, text);
    app.press(Key::Enter);
    app.wait_for("the search saved", |_| {
        saved(app.home())["view"]["regionals"]["query"] == text
    });
}
