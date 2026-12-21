/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.228457
+ Revised: 	2026/12/21 10:12:10.878771
*/

//! Buttons, badges, progress and messages.

use super::frame::{any, assert_every_look, assert_every_look_once, line, page, specimens};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon, Role,
    controls::{
        Button, Emphasis, IconButton, Link, ProgressBar, Tile, Tip, badge, hinted, role_badge,
        spinner, tag,
    },
    driver::{Inspect, serve},
    harness::{App as Harness, Key, State},
    messages,
    style::column,
    theme,
};
use gpui::{
    App, AppContext, Context, Div, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Window, div, px,
};
use serde_json::{Value, json};

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("buttons::the_page", |_, _| Buttons {
        pressed: Vec::new(),
        scroll: ScrollHandle::new(),
    });
}

struct Buttons {
    /// The names pressed, in order.
    pressed: Vec<&'static str>,
    scroll: ScrollHandle,
}

impl Inspect for Buttons {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({"pressed": self.pressed})
    }
}

const KINDS: [(Emphasis, &str, &str, Icon); 5] = [
    (
        Emphasis::Primary,
        "primary",
        "card.register",
        Icon::HowToReg,
    ),
    (
        Emphasis::Secondary,
        "secondary",
        "card.event_page",
        Icon::OpenInNew,
    ),
    (
        Emphasis::Quiet,
        "quiet",
        "card.prizes",
        Icon::EmojiEventsOutlined,
    ),
    (
        Emphasis::Accent,
        "accent",
        "settings.updates.skip",
        Icon::SkipNext,
    ),
    (
        Emphasis::Danger,
        "danger",
        "common.delete",
        Icon::DeleteOutline,
    ),
];

impl Buttons {
    fn press(
        name: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |page, _, _, cx| {
            page.pressed.push(name);
            cx.notify();
        })
    }

    fn kinds(cx: &Context<Self>) -> Vec<Div> {
        let works = KINDS.map(|(emphasis, name, words, icon)| {
            let button = Button::new(name, t(words)).emphasis(emphasis).icon(icon);
            any(button.on_click(Self::press(name, cx)))
        });
        let dimmed = KINDS.map(|(emphasis, name, words, icon)| {
            let button = Button::new(format!("{name}-off"), t(words)).emphasis(emphasis);
            let button = button.icon(icon).enabled(false);
            any(button.on_click(Self::press("disabled", cx)))
        });
        let plain = KINDS.map(|(emphasis, name, words, _)| {
            let button = Button::new(format!("{name}-plain"), t(words)).emphasis(emphasis);
            any(button)
        });
        let busy = Button::new("busy", t("shell.checking")).busy(true);
        vec![
            specimens("Buttons", cx)
                .child(line(works))
                .child(line(dimmed)),
            specimens("Without an icon, and at work", cx)
                .child(line(plain.into_iter().chain([any(busy)]))),
        ]
    }

    fn small(cx: &Context<Self>) -> Div {
        let icon = |id: &'static str, icon| {
            IconButton::new(id, icon, t("shell.check_now")).on_click(Self::press(id, cx))
        };
        let parts = [
            any(icon("refresh", Icon::Refresh)),
            any(icon("star", Icon::Star).emphasis(Emphasis::Accent)),
            any(icon("over", Icon::ChevronRight).over_picture()),
            any(icon("refresh-off", Icon::Refresh).enabled(false)),
            any(Link::new("link", "onepiece-cardgame.example")
                .tooltip(t("common.open_in_browser"))
                .on_click(Self::press("link", cx))),
        ];
        let tile = |id: &'static str, words: &str| {
            let content = div().p_3().w(px(190.0)).child(t(words));
            Tile::new(id, content).on_click(Self::press(id, cx))
        };
        let tiles = [
            any(tile("tile", "products.upcoming_only")),
            any(tile("tile-picked", "products.out_now").selected(true)),
            any(tile("tile-plain", "products.coming_soon").plain()),
        ];
        specimens("Icons, links and tiles", cx)
            .child(line(parts))
            .child(line(tiles))
    }

    fn labels(cx: &Context<Self>) -> Div {
        let badges = Role::ALL.map(|role| any(role_badge(format!("{role:?}"), role, cx)));
        let others = [
            any(badge("12", cx)),
            any(tag(t("events.level_regional"), cx)),
            any(hinted("hinted", badge("7 / 16", cx), t("card.going_tip"))),
        ];
        specimens("Badges", cx).child(line(badges.into_iter().chain(others)))
    }

    fn progress(cx: &Context<Self>) -> Div {
        let dim = theme::active(cx).fg_dim;
        let bars = [Some(0.0), Some(0.4), Some(1.0), None].map(ProgressBar);
        let bars = bars.map(|bar| any(div().w(px(150.0)).child(bar)));
        let parts = bars.into_iter().chain([spinner(24.0, dim, cx)]);
        specimens("Progress", cx).child(line(parts).gap_4())
    }

    fn says(cx: &mut Context<Self>) -> Div {
        // What the pointer brings up over a control, drawn in the page.
        let hint = any(div().child(cx.new(|_| Tip(t("card.going_tip").into()))));
        let done = Button::new("say-done", "Say it is done").on_click(|_, _, cx| {
            messages::show(t_with("common.copied", &[("what", &"Email")]), cx);
        });
        let failed = Button::new("say-failed", "Say it failed").on_click(|_, _, cx| {
            messages::error(t("settings.locked"), cx);
        });
        specimens("Messages, and a hint as the pointer shows it", cx).child(line([
            any(done),
            any(failed),
            hint,
        ]))
    }
}

impl Render for Buttons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut parts = Self::kinds(cx);
        parts.extend([
            Self::small(cx),
            Self::labels(cx),
            Self::progress(cx),
            Self::says(cx),
            column().h(px(40.0)),
        ]);
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("buttons::the_page")
}

#[test]
fn rendered_buttons_in_every_state() {
    let app = open();
    assert_every_look(&app, "buttons");
    app.close();
}

#[test]
fn rendered_a_click_presses_what_works_and_nothing_else() {
    let app = open();
    let every = ["primary", "danger", "refresh", "link", "tile"];
    for (clicks, name) in every.iter().enumerate() {
        app.click(name);
        app.wait_for(name, |state| state.page()["pressed"][clicks] == **name);
    }
    for name in ["primary-off", "danger-off", "refresh-off", "busy"] {
        app.click(name);
    }
    app.click("tile-picked");
    let state = app.wait_for("the last click", |state| {
        state.page()["pressed"][5] == "tile-picked"
    });
    assert_eq!(
        state.page()["pressed"].as_array().map(Vec::len),
        Some(6),
        "{state:?}"
    );
    app.close();
}

#[test]
fn rendered_messages_say_what_happened_and_leave_with_a_click() {
    let app = open();
    app.click("say-done");
    app.wait_for("what was done", |state| {
        state.messages() == [(false, "Email copied")]
    });
    app.click("say-failed");
    let both = app.wait_for("the failure", |state| state.messages().len() == 2);
    assert!(both.messages()[1].0, "a failure: {both:?}");
    assert_every_look_once(&app, "messages", |app| {
        let one_less = |left: usize| move |state: &State| state.messages().len() == left;
        app.click("message-1");
        app.wait_for("the first gone", one_less(1));
        app.click("message-2");
        app.wait_for("both gone", one_less(0));
        app.click("say-done");
        app.wait_for("what was done", one_less(1));
        app.click("say-failed");
        app.wait_for("the failure", one_less(2));
    });
    app.click("message-3");
    app.wait_for("the first gone", |state| state.messages().len() == 1);
    app.press(Key::Escape);
    app.close();
}

/// A test reads the words on a button by its name, in the language they were drawn in.
#[test]
fn rendered_a_button_tells_the_tests_its_words() {
    let app = open();
    let state = app.state();
    assert_eq!(state.label("busy"), Some("Checking for events…"));
    assert_eq!(state.label("say-done"), Some("Say it is done"));
    assert_eq!(state.label("nothing-of-that-name"), None);
    app.close();
}
