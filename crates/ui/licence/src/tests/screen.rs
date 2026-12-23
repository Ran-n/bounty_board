/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:15.939932
+ Revised: 	2026/12/22 18:32:03.697296
*/

//! What the screen does (`tests/ui/test_licence_view.py`).

mod following;

use super::made_up::{Answers, MadeUp};
use crate::{FromModel, LicenceData, LicenceScreen, Licensed, screen::Said};
use bounty_board_core::{Clock, log_capture::logs_at};
use bounty_board_i18n::t;
use bounty_board_licence::{
    LicenceChecks, LicenceKind, LicenceStatus, Tone,
    testing::{CANONICAL, FakeClavren, FakeLicenceRecord, KEY, LicenceWorld, OTHER_KEY},
    words::{SUPPORT_EMAIL, words},
};
use bounty_board_ui_shared::fields::InputEvent;
use gpui::{Entity, TestAppContext, VisualTestContext};
use jiff::{SignedDuration, ToSpan};
use serde_json::json;
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

/// A window on the screen, and how often it said that the app is licensed.
struct Shown<'a> {
    screen: Entity<LicenceScreen>,
    unlocked: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

fn show<'a>(made_up: &Arc<MadeUp>, cx: &'a mut TestAppContext) -> Shown<'a> {
    bounty_board_i18n::choose("en");
    let services = made_up.services();
    let (screen, cx) = cx.add_window_view(|window, cx| LicenceScreen::new(services, window, cx));
    let unlocked = Rc::new(Cell::new(0));
    let counted = Rc::clone(&unlocked);
    cx.update(|_, cx| {
        cx.subscribe(&screen, move |_, _: &Licensed, _| {
            counted.set(counted.get() + 1);
        })
        .detach();
    });
    cx.run_until_parked();
    Shown {
        screen,
        unlocked,
        cx,
    }
}

impl Shown<'_> {
    fn message(&mut self) -> String {
        self.screen
            .read_with(self.cx, |screen, _| screen.said().text())
    }

    fn tone(&mut self) -> Tone {
        self.screen
            .read_with(self.cx, |screen, _| screen.said().tone())
    }

    fn type_key(&mut self, key: &str) {
        self.screen.update(self.cx, |screen, cx| {
            screen.key().update(cx, |field, cx| field.set_text(key, cx));
        });
    }

    fn typed(&mut self) -> String {
        self.screen.read_with(self.cx, |screen, cx| {
            screen.key().read(cx).text().to_owned()
        })
    }

    /// Enter in the key field: the same as Activate.
    fn enter(&mut self) {
        self.screen.update(self.cx, |screen, cx| {
            screen
                .key()
                .update(cx, |_, cx| cx.emit(InputEvent::Submitted));
        });
        self.answered();
    }

    fn activate(&mut self, key: &str) {
        self.type_key(key);
        self.screen.update(self.cx, LicenceScreen::activate);
        self.answered();
    }

    fn check_now(&mut self) {
        self.screen.update(self.cx, LicenceScreen::check_now);
        self.answered();
    }

    /// Until the server has answered: it is asked on a thread gpui's test application doesn't wait for.
    fn answered(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.cx.run_until_parked();
            if !self.asking() {
                return;
            }
            assert!(Instant::now() < deadline, "the server never answered");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn asking(&mut self) -> bool {
        self.screen
            .read_with(self.cx, |screen, _| screen.is_asking())
    }

    fn confirmable(&mut self) -> bool {
        self.screen
            .read_with(self.cx, |screen, _| screen.is_confirmable())
    }

    /// Whether the key field has the keyboard.
    fn focused(&mut self) -> bool {
        let screen = self.screen.clone();
        self.cx
            .update(|window, cx| screen.read(cx).key().read(cx).is_focused(window))
    }

    /// Before another window opens: there is one in the app.
    fn close(self) {
        self.cx.update(|window, _| window.remove_window());
        self.cx.run_until_parked();
    }

    fn unfocus(&mut self) {
        self.cx.update(|window, _| window.blur());
        assert!(!self.focused());
    }
}

fn said(kind: LicenceKind) -> String {
    words().status_text(&LicenceStatus::of(kind))
}

#[gpui::test]
fn test_a_new_computer_is_asked_for_its_key(cx: &mut TestAppContext) {
    let mut shown = show(&MadeUp::new(), cx);
    assert_eq!(shown.message(), said(LicenceKind::NeedsActivation));
    assert_eq!(shown.tone(), Tone::Plain);
    assert!(shown.focused() && !shown.confirmable());
}

#[gpui::test]
fn test_a_good_key_unlocks(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    let mut shown = show(&made_up, cx);
    shown.activate(&KEY.to_lowercase());
    assert_eq!(shown.unlocked.get(), 1);
    assert!(made_up.licence.status().licensed());
    assert_eq!(
        shown.typed(),
        "",
        "the key isn't left on a screen that may come back"
    );
}

#[gpui::test]
fn test_pressing_enter_in_the_field_activates(cx: &mut TestAppContext) {
    let mut shown = show(&MadeUp::new(), cx);
    shown.type_key(KEY);
    shown.enter();
    assert_eq!(shown.unlocked.get(), 1);
}

#[gpui::test]
fn test_a_malformed_key_is_refused_at_once(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    let mut shown = show(&made_up, cx);
    shown.type_key("BRN-12");
    shown.screen.update(shown.cx, LicenceScreen::activate);
    assert!(!shown.asking(), "the server isn't asked");
    assert_eq!(shown.message(), said(LicenceKind::InvalidKey));
    assert_eq!(made_up.world.server.calls(), []);
    assert_eq!(shown.unlocked.get(), 0);
}

/// What the server is made to answer with, the key typed, and the status that gives.
type Refused = (fn(&FakeClavren), &'static str, LicenceKind);

#[gpui::test]
fn test_each_refusal_is_said_in_words_and_the_field_works_again(cx: &mut TestAppContext) {
    let elsewhere = |server: &FakeClavren| {
        server.update_licence(CANONICAL, |licence| {
            licence.device = Some("another".to_owned());
        });
    };
    let revoked =
        |server: &FakeClavren| server.update_licence(CANONICAL, |licence| licence.revoked = true);
    let cases: [Refused; 5] = [
        (|_| (), OTHER_KEY, LicenceKind::InvalidKey),
        (elsewhere, KEY, LicenceKind::AlreadyActivatedElsewhere),
        (revoked, KEY, LicenceKind::Revoked),
        (
            FakeClavren::withdraw_product,
            KEY,
            LicenceKind::ProductUnavailable,
        ),
        (FakeClavren::go_down, KEY, LicenceKind::Unreachable),
    ];
    for (refuse, key, kind) in cases {
        let made_up = MadeUp::new();
        refuse(&made_up.world.server);
        let mut shown = show(&made_up, &mut *cx);
        shown.activate(key);
        assert_eq!(shown.unlocked.get(), 0, "{kind}");
        assert_eq!(shown.message(), said(kind));
        assert_eq!(shown.tone(), Tone::Problem, "{kind}");
        assert_eq!(shown.typed(), key, "to be corrected");
        assert!(!shown.asking() && shown.focused(), "{kind}");
        shown.close();
    }
}

#[gpui::test]
fn test_rate_limited_says_how_many_minutes(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    let body = json!({"error": "rate_limited"});
    made_up.world.server.answer_next(429, Some(body), Some(600));
    let mut shown = show(&made_up, cx);
    shown.activate(KEY);
    assert_eq!(shown.message(), "Too many attempts. Try again in 10 min.");
}

#[gpui::test]
fn test_the_field_is_busy_while_the_server_answers(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    made_up.answer(Answers::Held);
    let mut shown = show(&made_up, cx);
    shown.type_key(KEY);
    shown.screen.update(shown.cx, LicenceScreen::activate);
    shown.cx.run_until_parked();
    assert!(shown.asking());
    // Asked again meanwhile, by a second Enter or a check: one question at a time.
    shown.screen.update(shown.cx, LicenceScreen::activate);
    shown.screen.update(shown.cx, LicenceScreen::check_now);
    made_up.answer(Answers::AtOnce);
    shown.answered();
    assert_eq!(made_up.world.server.calls().len(), 1);
    assert_eq!(shown.unlocked.get(), 1);
}

#[gpui::test]
fn test_a_licence_that_cant_be_saved_says_so(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    made_up.world.store.fail_saves();
    let mut shown = show(&made_up, cx);
    shown.activate(KEY);
    let email: [(&str, &dyn std::fmt::Display); 1] = [("email", &SUPPORT_EMAIL)];
    let words = bounty_board_i18n::t_with("licence.save_failed", &email);
    assert_eq!((shown.message(), shown.unlocked.get()), (words, 0));
    assert_eq!(shown.tone(), Tone::Problem);
}

/// The licence panics where Python raised an exception nobody expects: the screen says so and works again, for a key
/// and for a check alike.
#[gpui::test]
fn test_a_bug_while_activating_is_said_as_one(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    made_up.answer(Answers::Panic);
    let ((), log) = logs_at(tracing::Level::ERROR, || {
        let mut shown = show(&made_up, cx);
        shown.activate(KEY);
        assert_eq!(shown.message(), t("failure.bug"));
        shown.check_now();
        assert_eq!(shown.message(), t("failure.bug"));
        assert!(!shown.asking() && shown.focused());
    });
    for what in ["licence activation", "licence check"] {
        assert!(
            log.contains(&format!("{what} failed: division by zero")),
            "{log}"
        );
    }
}

/// The same with the licence itself: the server asks for a longer wait than Python could hold.
#[gpui::test]
fn regression_a_wait_the_licence_cannot_hold_is_said_as_a_bug(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    let body = json!({"error": "rate_limited"});
    let server = &made_up.world.server;
    server.answer_next(429, Some(body), Some(u64::MAX));
    let mut shown = show(&made_up, cx);
    shown.activate(KEY);
    assert_eq!(shown.message(), t("failure.bug"));
    shown.activate(KEY);
    assert_eq!(shown.unlocked.get(), 1);
}

/// Activated, then thirty days without internet.
fn needs_check() -> Arc<MadeUp> {
    let made_up = MadeUp::new();
    let status = made_up.licence.activate(KEY).expect("activates");
    assert!(status.licensed());
    made_up.world.clock.advance((31 * 24).hours());
    assert_eq!(made_up.licence.status().kind, LicenceKind::NeedsCheck);
    made_up
}

#[gpui::test]
fn test_a_licence_to_confirm_offers_check_now(cx: &mut TestAppContext) {
    let mut shown = show(&needs_check(), cx);
    assert!(shown.confirmable());
    assert_eq!(shown.message(), said(LicenceKind::NeedsCheck));
    assert_eq!(shown.tone(), Tone::Plain);
    shown.check_now();
    assert_eq!(shown.unlocked.get(), 1);
}

#[gpui::test]
fn test_check_now_offline_says_so(cx: &mut TestAppContext) {
    let made_up = needs_check();
    made_up.world.server.go_down();
    let mut shown = show(&made_up, cx);
    shown.check_now();
    assert_eq!(shown.message(), t("licence.check_failed"));
    assert_eq!(shown.unlocked.get(), 0);
    assert!(shown.confirmable(), "to try again");
}

#[gpui::test]
fn test_check_now_finding_the_licence_revoked_says_so_and_takes_a_new_key(cx: &mut TestAppContext) {
    let made_up = needs_check();
    let server = &made_up.world.server;
    server.update_licence(CANONICAL, |licence| licence.revoked = true);
    let mut shown = show(&made_up, cx);
    shown.check_now();
    assert_eq!(shown.message(), said(LicenceKind::Revoked));
    assert!(!shown.confirmable() && shown.focused());
    assert_eq!(shown.unlocked.get(), 0);
}

#[gpui::test]
fn test_an_expired_licence_says_when_it_ended(cx: &mut TestAppContext) {
    let made_up = MadeUp::new();
    let clock = &made_up.world.clock;
    let ends = clock.now() + SignedDuration::from_hours(48);
    let record = FakeLicenceRecord {
        expires_at: Some(ends),
        ..FakeLicenceRecord::default()
    };
    made_up.world.server.set_licence(CANONICAL, record);
    made_up.licence.activate(KEY).expect("activates");
    clock.advance(72.hours());
    made_up.licence.check().expect("an answer");
    let mut shown = show(&made_up, cx);
    let day = jiff::tz::TimeZone::system().to_datetime(ends);
    let day = bounty_board_i18n::format_date(day, "date").expect("a date");
    let message = shown.message();
    assert!(message.contains(&day), "{message}");
}

/// The window gives the screen the keyboard when it shows it again (back from Settings, a licence that stopped
/// holding): its key field takes it.
#[gpui::test]
fn unit_the_screen_s_focus_is_its_key_field(cx: &mut TestAppContext) {
    use gpui::Focusable;
    let mut shown = show(&MadeUp::new(), cx);
    shown.unfocus();
    let screen = shown.screen.clone();
    shown.cx.update(|window, cx| {
        let field = screen.read(cx).focus_handle(cx);
        window.focus(&field);
    });
    assert!(shown.focused());
}

#[gpui::test]
fn test_after_a_refusal_the_key_field_has_the_focus_again(cx: &mut TestAppContext) {
    let mut shown = show(&MadeUp::new(), cx);
    for key in ["BRN-12", OTHER_KEY] {
        shown.unfocus();
        shown.activate(key);
        assert!(shown.focused(), "{key}");
    }
}

#[gpui::test]
fn test_refocusing_after_the_window_closed_is_skipped(cx: &mut TestAppContext) {
    let ((), log) = logs_at(tracing::Level::INFO, || {
        let shown = show(&MadeUp::new(), cx);
        let Shown { screen, cx, .. } = shown;
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        cx.cx.update(|cx| {
            screen.update(cx, |screen, cx| screen.focus_key(cx));
        });
    });
    assert!(log.contains("key field not focused"), "{log}");
}

/// A key can't be longer than 40 letters: no more of a pasted text is kept.
#[gpui::test]
fn unit_what_is_typed_past_the_longest_key_is_dropped(cx: &mut TestAppContext) {
    let mut shown = show(&MadeUp::new(), cx);
    shown.type_key(&"é".repeat(60));
    shown.screen.update(shown.cx, |screen, cx| {
        screen
            .key()
            .update(cx, |_, cx| cx.emit(InputEvent::Changed));
    });
    shown.cx.run_until_parked();
    assert_eq!(shown.typed(), "é".repeat(40));
}

/// The screen is made once, with the window, and shown again whenever the licence stops holding: it must say why then,
/// not what it said at the start.
#[gpui::test]
fn regression_a_licence_that_stops_holding_is_said_on_the_screen_already_made(
    cx: &mut TestAppContext,
) {
    let made_up = MadeUp::new();
    made_up.licence.activate(KEY).expect("activates");
    let mut shown = show(&made_up, cx);
    assert!(!shown.focused(), "the tabs have the keyboard");
    let server = &made_up.world.server;
    server.update_licence(CANONICAL, |licence| licence.revoked = true);
    made_up.licence.check().expect("an answer");
    made_up.tell();
    shown.cx.run_until_parked();
    assert_eq!(shown.message(), said(LicenceKind::Revoked));
    assert!(shown.focused());
}

/// The answer to the user's own question isn't talked over by the daily check.
#[gpui::test]
fn unit_a_change_heard_while_the_server_is_asked_waits_for_the_answer(cx: &mut TestAppContext) {
    let made_up = needs_check();
    made_up.answer(Answers::Held);
    let mut shown = show(&made_up, cx);
    shown.screen.update(shown.cx, LicenceScreen::check_now);
    made_up.tell();
    shown.cx.run_until_parked();
    assert!(shown.asking());
    made_up.answer(Answers::AtOnce);
    shown.answered();
    assert_eq!(shown.unlocked.get(), 1);
}

#[gpui::test]
fn unit_what_is_said_follows_the_fact_not_the_words(cx: &mut TestAppContext) {
    let shown = show(&MadeUp::new(), cx);
    shown.screen.read_with(shown.cx, |screen, _| {
        let status = LicenceStatus::of(LicenceKind::NeedsActivation);
        assert_eq!(screen.said(), &Said::Status(status));
    });
}

#[test]
fn unit_the_models_own_licence_serves_the_screen() {
    let world = LicenceWorld::new();
    let licence = Arc::new(world.licence());
    let checks = Arc::new(LicenceChecks::new(licence.clone()));
    let data = FromModel { licence, checks };
    let (sender, told) = std::sync::mpsc::channel();
    data.on_change(Arc::new(move || sender.send(()).expect("heard")));
    assert_eq!(data.status().kind, LicenceKind::NeedsActivation);
    assert!(data.activate(KEY).expect("activates").licensed());
    world
        .server
        .update_licence(CANONICAL, |licence| licence.revoked = true);
    world.clock.advance(25.hours());
    data.checks.run_once();
    assert_eq!(told.try_recv(), Ok(()));
    assert_eq!(data.status().kind, LicenceKind::Revoked);
    let checked = data.check().expect("an answer").kind;
    assert_eq!(
        checked,
        LicenceKind::NeedsActivation,
        "nothing is left to check"
    );
}
