/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:48:47.643406
+ Revised: 	2026/12/22 15:48:47.643406
*/

//! What the screen follows without being told, and the licence server's page on how to get a key.

use super::{MadeUp, show};
use bounty_board_licence::{
    LicenceKind, LicenceStatus,
    testing::{CANONICAL, KEY},
    words::words,
};
use std::{cell::RefCell, rc::Rc};

/// The screen is made as the window opens, while the licence holds, and kept: a check from Settings tells nobody, and
/// the screen shown when the licence no longer holds says why rather than what it said at the start.
#[gpui::test]
fn regression_the_screen_says_what_a_check_it_was_not_told_of_found(cx: &mut gpui::TestAppContext) {
    let made_up = MadeUp::new();
    made_up.licence.activate(KEY).expect("activates");
    let mut shown = show(&made_up, cx);
    assert!(
        shown.message().starts_with("Licensed"),
        "{}",
        shown.message()
    );
    made_up.world.server.reset(CANONICAL);
    let found = made_up.licence.check().expect("an answer");
    assert!(!found.licensed());
    shown.cx.update(|window, _| window.refresh());
    shown.cx.run_until_parked();
    assert_eq!(shown.message(), words().status_text(&found));
}

/// What an answer said stays while the licence itself is as it was: a key refused without asking keeps its words.
#[gpui::test]
fn unit_a_refusal_stays_while_the_licence_is_as_it_was(cx: &mut gpui::TestAppContext) {
    let made_up = MadeUp::new();
    let mut shown = show(&made_up, cx);
    shown.activate("not a key");
    let refused = words().status_text(&LicenceStatus::of(LicenceKind::InvalidKey));
    shown.cx.update(|window, _| window.refresh());
    shown.cx.run_until_parked();
    assert_eq!(shown.message(), refused);
}

#[gpui::test]
fn test_how_to_get_a_key_opens_the_licence_servers_page(cx: &mut gpui::TestAppContext) {
    let made_up = MadeUp::new();
    let shown = show(&made_up, cx);
    let opened: Rc<RefCell<Vec<String>>> = Rc::default();
    let opens = Rc::clone(&opened);
    shown.screen.update(shown.cx, |screen, cx| {
        let open = move |url: &str, _: &mut gpui::App| opens.borrow_mut().push(url.to_owned());
        screen.set_link_opener(Rc::new(open));
        screen.open_apply_page(cx);
    });
    let page = "https://clavren.breren.com/apply?product=bounty-board";
    assert_eq!(*opened.borrow(), [page]);
}
