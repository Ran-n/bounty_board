/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:53:20.099986
+ Revised: 	2026/12/20 12:26:05.209733
*/

//! Desktop tests: the real executable on the demo world (`src/demo.rs`) in a scratch data folder, driven through
//! `bounty_board_ui_shared::harness` (posted input, its state asked, `PrintWindow`) and closed by each way out. The
//! window is cloaked (`--test-driver`): it never shows, never takes the keyboard; set
//! `BOUNTY_BOARD_SHOW_TEST_WINDOW=1` to watch. Each run has its own data folder, so runs side by side never meet.
//!
//! Each tab has a folder here for the tests of it in the whole window (its `mod.rs` is where they start, so a module
//! it adds lands in that folder too), and one of the same name under `tests/baselines` once it has a baseline. How to write one: docs/development.md, "A rendered test".

#![cfg(windows)]

use bounty_board_ui_shared::harness::{App, Launch};

#[path = "desktop/alone.rs"]
mod alone;
#[path = "desktop/lifecycle.rs"]
mod lifecycle;
#[path = "desktop/shell.rs"]
mod shell;

#[path = "desktop/alerts/mod.rs"]
mod alerts;
#[path = "desktop/events/mod.rs"]
mod events;
#[path = "desktop/licence/mod.rs"]
mod licence;
#[path = "desktop/map/mod.rs"]
mod map;
#[path = "desktop/players/mod.rs"]
mod players;
#[path = "desktop/products/mod.rs"]
mod products;
#[path = "desktop/settings/mod.rs"]
mod settings;
#[path = "desktop/stores/mod.rs"]
mod stores;
#[path = "desktop/tournaments/mod.rs"]
mod tournaments;

/// The app as a driven window.
fn app() -> Launch {
    Launch::app(env!("CARGO_BIN_EXE_bounty-board"))
}

/// The app's window on the demo world, the tab `key` opened with a click.
fn on_tab(key: &str) -> App {
    let app = App::drawn(app());
    app.click(&format!("tab-{key}"));
    app.wait_for("the tab", |state| state.page()["tab"] == key);
    app
}
