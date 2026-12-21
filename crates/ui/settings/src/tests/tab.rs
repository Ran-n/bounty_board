/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:20.658607
+ Revised: 	2026/12/20 15:59:20.658607
*/

//! The tab as a whole: opening it again, what it asks of the window, the Credits page.

use super::{
    made_up::World,
    shown::{Shown, act, show},
};
use bounty_board_settings::{LoadProblem, ViewState};
use bounty_board_ui_shared::tab::{Request, Tab, Taken};
use gpui::{Keystroke, TestAppContext};
use serde_json::Value;

const VIGO: &str = "Vigo, Spain";

/// In Rust the tab asks the window, which always has a map to open: there is no button without one. The click itself
/// is in `rendered_pick_on_map_asks_for_the_map`.
#[gpui::test]
fn test_pick_on_map_only_when_the_map_can_be_opened(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    assert!(shown.asked.borrow().is_empty());
    act!(shown, home, |_home, cx| cx.emit(Request::PickHomeOnMap));
    assert_eq!(*shown.asked.borrow(), [Request::PickHomeOnMap]);
}

#[gpui::test]
fn unit_a_field_in_use_is_never_replaced_by_the_window(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    let refreshes = shown
        .tab
        .read_with(shown.cx, |tab, _| tab.refreshes_itself());
    assert!(!refreshes);
}

/// What another tab changed is shown when this one is opened again, and a refused value is forgotten.
#[gpui::test]
fn unit_opening_the_tab_again_shows_what_is_saved(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let radius = act!(shown, stores, |stores, _cx| stores.numbers()[0]
        .field()
        .clone());
    shown.type_in(&radius, "far");
    assert!(shown.error_of(&radius).is_some());
    shown
        .world
        .change(|settings| settings.stores.radius_km = 80);
    shown.again();
    let radius = act!(shown, stores, |stores, _cx| stores.numbers()[0]
        .field()
        .clone());
    assert_eq!(shown.text_of(&radius), "80");
    assert_eq!(shown.error_of(&radius), None);
}

#[gpui::test]
fn unit_why_the_settings_are_the_defaults_is_said_first(cx: &mut TestAppContext) {
    let world = World::new();
    let backup = "settings.json.bad".to_owned();
    *super::made_up::locked(&world.settings.problem) = Some(LoadProblem::Reset { backup });
    let told = show(world, cx).told();
    let warning = told["warning"].as_str().unwrap_or_default();
    assert!(
        warning.starts_with("Settings file was unreadable"),
        "{warning}"
    );
}

/// Everything of this tab is a setting, saved as it is changed: hiding the window has nothing more to save.
#[gpui::test]
fn unit_the_tab_has_no_state_of_its_own_to_save(cx: &mut TestAppContext) {
    let shown = show(World::new().at_home(), cx);
    let mut view = ViewState::default();
    shown
        .tab
        .read_with(shown.cx, |tab, _| tab.save_into(&mut view));
    assert_eq!(view, ViewState::default());
}

fn press(shown: &mut Shown, key: &str) -> Taken {
    let key = Keystroke::parse(key).expect("a key");
    shown.tab.update(shown.cx, |tab, cx| tab.on_key(&key, cx))
}

#[gpui::test]
fn unit_escape_leaves_the_credits_and_nothing_else(cx: &mut TestAppContext) {
    let mut shown = show(World::new().at_home(), cx);
    assert_eq!(press(&mut shown, "escape"), Taken::No);
    shown.tab.update(shown.cx, |tab, cx| tab.open_credits(cx));
    assert!(shown.told()["credits"].is_object());
    assert_eq!(press(&mut shown, "a"), Taken::No);
    assert_eq!(press(&mut shown, "escape"), Taken::Yes);
    let told = shown.told();
    assert_eq!(told["credits"], Value::Null);
    assert_eq!(told["home"]["place"], VIGO);
}

/// Opened again, or at its updates, the tab shows its sections.
#[gpui::test]
fn unit_the_credits_close_when_the_tab_is_opened_again(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.tab.update(shown.cx, |tab, cx| tab.open_credits(cx));
    shown.again();
    assert_eq!(shown.told()["credits"], Value::Null);
    shown.tab.update(shown.cx, |tab, cx| tab.open_credits(cx));
    shown.tab.update(shown.cx, |tab, cx| tab.reveal_updates(cx));
    assert_eq!(shown.told()["credits"], Value::Null);
}
