/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:08:27.264810
+ Revised: 	2026/12/21 21:34:17.787674
*/

//! The parity sign-off's proof for the settings no other test of the tab types into or switches one by one
//! (docs/parity.md, "Settings"): the alert timings, the mail account and every alert switch, each shown as saved and
//! saved as changed. The file and a restart are `bounty-board-settings`' (`test_every_setting_survives_a_restart`).

use super::{
    made_up::World,
    shown::{Shown, act, show},
};
use bounty_board_settings::{AlertSwitch, Settings};
use bounty_board_ui_shared::fields::SavingField;
use gpui::{Entity, TestAppContext};

fn timing(shown: &mut Shown, at: usize) -> Entity<SavingField> {
    act!(shown, alerts, |alerts, _cx| alerts.timing_fields()[at]
        .field()
        .clone())
}

fn mail(shown: &mut Shown, at: usize) -> Entity<SavingField> {
    act!(shown, channels, |channels, _cx| channels.mail_fields()[at]
        .field()
        .clone())
}

/// A field shows `saved`, takes `typed`, and what `current` reads of the settings is then `kept`.
struct Case<T> {
    saved: &'static str,
    typed: &'static str,
    current: fn(&Settings) -> T,
    kept: T,
}

fn shows_then_saves<T: PartialEq + std::fmt::Debug>(
    shown: &mut Shown,
    field: &Entity<SavingField>,
    case: Case<T>,
) {
    assert_eq!(shown.text_of(field), case.saved);
    shown.type_in(field, case.typed);
    assert_eq!(shown.error_of(field), None, "{}", case.typed);
    assert_eq!((case.current)(&shown.world.current()), case.kept);
}

fn number(
    saved: &'static str,
    typed: &'static str,
    current: fn(&Settings) -> i64,
    kept: i64,
) -> Case<i64> {
    Case {
        saved,
        typed,
        current,
        kept,
    }
}

fn text(
    saved: &'static str,
    typed: &'static str,
    current: fn(&Settings) -> String,
    kept: &str,
) -> Case<String> {
    Case {
        saved,
        typed,
        current,
        kept: kept.to_owned(),
    }
}

#[gpui::test]
fn test_every_alert_timing_shows_what_is_saved_and_saves_what_is_typed(cx: &mut TestAppContext) {
    let world = World::new();
    world.change(|settings| {
        settings.remind_days_before = 7;
        settings.release_remind_days_before = 2;
        settings.registration_lead_minutes = 45;
        settings.check_interval_hours = 12;
    });
    let mut shown = show(world, cx);
    let cases = [
        number("7", "10", |s| s.remind_days_before, 10),
        number("2", "0", |s| s.release_remind_days_before, 0),
        number("45", "90", |s| s.registration_lead_minutes, 90),
        number("12", "6", |s| s.check_interval_hours, 6),
    ];
    for (at, case) in cases.into_iter().enumerate() {
        let field = timing(&mut shown, at);
        shows_then_saves(&mut shown, &field, case);
    }
}

#[gpui::test]
fn test_every_mail_field_shows_what_is_saved_and_saves_what_is_typed(cx: &mut TestAppContext) {
    let world = World::new();
    world.change(|settings| {
        settings.email.sender = "me@mail.test".to_owned();
        settings.email.recipient = "you@mail.test".to_owned();
    });
    let mut shown = show(world, cx);
    let cases = [
        text(
            "me@mail.test",
            " ana@mail.test ",
            |s| s.email.sender.clone(),
            "ana@mail.test",
        ),
        text(
            "you@mail.test",
            "bo@mail.test",
            |s| s.email.recipient.clone(),
            "bo@mail.test",
        ),
        text(
            "smtp.gmail.com",
            "smtp.mail.test",
            |s| s.email.smtp_host.clone(),
            "smtp.mail.test",
        ),
    ];
    for (at, case) in cases.into_iter().enumerate() {
        let field = mail(&mut shown, at);
        shows_then_saves(&mut shown, &field, case);
    }
    let port = mail(&mut shown, 3);
    shows_then_saves(
        &mut shown,
        &port,
        number("465", "587", |s| s.email.smtp_port, 587),
    );
}

#[gpui::test]
fn test_every_alert_switch_is_saved_off_and_on(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    for which in AlertSwitch::ALL {
        let was = which.is_on(&shown.world.current().alerts);
        act!(shown, alerts, |alerts, cx| alerts.switch(which, &!was, cx));
        assert_eq!(
            which.is_on(&shown.world.current().alerts),
            !was,
            "{}",
            which.name()
        );
        act!(shown, alerts, |alerts, cx| alerts.switch(which, &was, cx));
        assert_eq!(
            which.is_on(&shown.world.current().alerts),
            was,
            "{}",
            which.name()
        );
    }
}
