/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.742350
+ Revised: 	2026/12/22 11:08:51.435911
*/

//! `desktop_real`: what only the real mouse and keyboard show. Windows moves a window dragged by its title, not the
//! app; the notification area tells the tray icon only of a click it saw; Ctrl comes from the keyboard's state; the
//! wheel goes where the real cursor is; an input method composes from real keys. These take over the cursor and the
//! keyboard, and show the window, so they are ignored unless asked for, and run alone, with nobody at the computer:
//!
//! `cargo test -p bounty-board --test desktop -- --ignored --test-threads=1 real::`
//!
//! Two more need a window in sight rather than real input: the TCG+ window of `bounty-board.exe sign-in` on the local
//! fake site ([`sign_in`]) and a toast under the app's own id ([`toast`]). Nobody at the PC: the `desktop-real` workflow
//! (`.github/workflows/desktop-real.yml`) runs the whole group on a GitHub-hosted runner.

mod sign_in;
mod toast;

use super::{
    app, saved,
    shell::place,
    tray::{assert_quit_cleanly, keep_in_tray},
};
use bounty_board::demo::TWISTS_ENV;
use bounty_board_ui_shared::harness::{
    App, CONTROL, JAPANESE_IME, Key, Launch, Seen, State, TrayEntry,
};

/// The window shown, as these need: a cloaked one takes no real input.
const SHOW: (&str, &str) = ("BOUNTY_BOARD_SHOW_TEST_WINDOW", "1");
/// `VK_A`.
const A: u16 = 0x41;
/// `VK_RETURN`.
const ENTER: u16 = 0x0d;
/// `VK_BACK`: Backspace.
const BACKSPACE: u16 = 0x08;
/// How far the window is dragged by its title.
const MOVED_BY: (i32, i32) = (80, 30);

fn shown(launch: Launch) -> App {
    let app = App::drawn(launch.environment(SHOW.0, SHOW.1));
    app.real_input().to_front();
    app
}

fn on(tab: &str, app: &App) {
    app.click(&format!("tab-{tab}"));
    app.wait_for("the tab", |state| state.page()["tab"] == tab);
}

#[test]
#[ignore = "desktop_real: takes over the mouse; run alone, with nobody at the computer"]
fn test_clicking_the_tray_icon_shows_the_window_again() {
    let mut app = shown(app().environment(TWISTS_ENV, "tray"));
    keep_in_tray(&app);
    app.click("hide-to-tray");
    app.wait_until(Seen::Hidden);
    let icon = app.tray().on_screen();
    let icon = icon.expect("the icon's place: pin it to the taskbar, out of the overflow area");
    app.real_input().click_on_screen(icon);
    app.wait_until(Seen::Shown);
    app.state(); // it answers again
    // Kept in the tray, the window's cross would only hide it again: the tray's Quit ends the app.
    app.tray().choose(TrayEntry::Quit);
    assert_quit_cleanly(&mut app);
}

#[test]
#[ignore = "desktop_real: takes over the keyboard; run alone, with nobody at the computer"]
fn test_ctrl_a_in_the_search_selects_it_for_replacing() {
    let app = shown(app());
    on("regionals", &app);
    let hand = app.real_input();
    hand.click("tournaments-search");
    app.wait_for("the keyboard in the search box", |state| {
        state.page()["shown"]["filters"]["searching"] == true
    });
    app.type_text("porto");
    app.wait_for("the search typed", |state| {
        state.page()["shown"]["filters"]["query"] == "porto"
    });
    hand.chord(&[CONTROL, A]);
    app.wait_for("the search selected", |state| {
        state.selection("tournaments-search") == Some("porto")
    });
    app.type_text("bordeaux");
    app.press(Key::Enter);
    app.wait_for("the search replaced by the new text", |_| {
        saved(app.home())["view"]["regionals"]["query"] == "bordeaux"
    });
    app.close();
}

#[test]
#[ignore = "desktop_real: takes over the mouse; run alone, with nobody at the computer"]
fn test_the_wheel_scrolls_settings_to_its_last_section() {
    let app = shown(app());
    on("settings", &app);
    let hand = app.real_input();
    let last = "system-close-to-tray";
    let top = |state: &State| state.whole(last).map(|place| place.top);
    let mut state = app.state();
    let first = top(&state);
    for _ in 0..90 {
        if state.visible(last).is_some() && state.visible(last) == state.whole(last) {
            break;
        }
        let before = top(&state);
        hand.wheel("settings", 1); // a notch at a time, the next once this one's effect is seen
        state = app.wait_for("the page scrolled", |now| top(now) != before);
    }
    assert!(
        top(&state) < first,
        "the settings page did not scroll: {first:?}, then {:?}",
        top(&state)
    );
    hand.click(last); // only where it is once scrolled to the end
    app.wait_for("the tray switch, reached by the wheel", |_| {
        saved(app.home())["close_to_tray"] == true
    });
    hand.click(last);
    app.wait_for("the tray switch off again", |_| {
        saved(app.home())["close_to_tray"] == false
    });
    app.close();
}

#[test]
#[ignore = "desktop_real: takes over the mouse; run alone, with nobody at the computer"]
fn test_the_window_comes_back_where_it_was_dragged() {
    let shown_again = || super::app().environment(SHOW.0, SHOW.1);
    let app = shown(app());
    let first = drag(&app);
    let home = app.close_and_keep();
    let kept = saved_place(home.path());
    let app = App::start_in(home, shown_again());
    app.wait_for("the window", |state| state.frame() > 0);
    assert_eq!(place(app.window())[..2], first, "where it was dragged");
    // gpui saves the place of the window's inside, not of its frame: a second drag moves the saved place as much.
    app.real_input().to_front();
    let second = drag(&app);
    let home = app.close_and_keep();
    assert_eq!(
        saved_place(home.path()),
        [kept[0] + MOVED_BY.0, kept[1] + MOVED_BY.1]
    );
    let app = App::start_in(home, shown_again());
    app.wait_for("the window", |state| state.frame() > 0);
    assert_eq!(
        place(app.window())[..2],
        second,
        "where it was dragged again"
    );
    app.close();
}

/// Drag the window by its title by [`MOVED_BY`] and wait until it is there: where its frame went.
fn drag(app: &App) -> [i32; 2] {
    let before = place(app.window());
    app.real_input().drag_by_the_title_bar(MOVED_BY);
    let moved_to = [before[0] + MOVED_BY.0, before[1] + MOVED_BY.1];
    app.wait_for("the window to follow the drag", |_| {
        place(app.window())[..2] == moved_to
    });
    moved_to
}

/// Where the saved place of the window says its inside is, in pixels.
fn saved_place(home: &std::path::Path) -> [i32; 2] {
    let kept = &saved(home)["view"]["window"];
    [&kept["left"], &kept["top"]].map(|at| {
        let at = at
            .as_f64()
            .unwrap_or_else(|| panic!("no saved place: {kept}"));
        at as i32
    })
}

/// The first player's country list opened by a real click, `jap` typed in its search and Japan listed.
fn countries_searched_for_jap(app: &App) {
    on("players", app);
    app.real_input().click("player-1-country");
    app.wait_for("the list", |state| {
        state.visible("player-1-country-list").is_some()
    });
    app.type_text("jap");
    app.wait_for("Japan", |state| {
        state.visible("player-1-country-JP").is_some()
    });
}

/// With a Japanese input method, the Enter that ends a composition in the country list's search went to the list too:
/// it picked the first row and closed it. Needs the Microsoft IME for Japanese among the user's input languages (it
/// fails, saying so, before switching anything when it isn't); the input language the window had, and its input
/// method's switch, come back after. Each key's effect is waited for before the next: keys sent are queued in order,
/// while the input method's switch is turned at once.
#[test]
#[ignore = "desktop_real: takes over the keyboard and needs the Japanese input method; run alone"]
fn regression_the_enter_that_ends_a_composition_picks_no_country() {
    const SEARCH: &str = "player-1-country-search";
    let app = shown(app());
    let hand = app.real_input();
    countries_searched_for_jap(&app);
    let japanese = app.input_language(&JAPANESE_IME);
    let ime = app.input_method_on();
    hand.to_front();
    hand.keys(&[A]);
    app.wait_for("あ being composed in the search", |state| {
        state.composing(SEARCH) == Some("あ") && state.text(SEARCH) == Some("japあ")
    });
    hand.chord(&[ENTER]);
    let state = app.wait_for("the composition ended", |state| {
        state.composing(SEARCH).is_none()
    });
    assert_eq!(state.text(SEARCH), Some("japあ"), "kept as typed");
    assert!(
        state.visible("player-1-country-list").is_some(),
        "nothing was picked: the list stays"
    );
    ime.off();
    hand.chord(&[BACKSPACE]);
    app.wait_for("あ taken back: Japan in the list still open", |state| {
        state.text(SEARCH) == Some("jap")
            && state.visible("player-1-country-list").is_some()
            && state.visible("player-1-country-JP").is_some()
    });
    app.press(Key::Escape);
    app.wait_for("the list closed by Escape", |state| {
        state.visible("player-1-country-list").is_none()
    });
    drop(ime);
    japanese.restore();
    app.state(); // it answers with its own input language back
    app.close();
}
