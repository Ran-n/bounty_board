/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:15.291813
+ Revised: 	2026/12/20 16:18:45.277671
*/

//! Checkboxes, switches, sliders, segments, dropdowns and menus.

use super::frame::{any, assert_every_look, line, page, specimens};
use bounty_board_core::option_filter::Ticked;
use bounty_board_events::phone_countries::PHONE_COUNTRIES;
use bounty_board_i18n::{FLAGS, LANGUAGES, t, t_with};
use bounty_board_ui_shared::{
    Icon,
    controls::{
        Checkbox, Choice, Dropdown, MenuButton, MenuItem, Segmented, Slider, Switch, panel,
        right_click_menu,
    },
    driver::{Inspect, serve},
    harness::{App as Harness, Key, State},
};
use gpui::{
    App, Context, Div, IntoElement, ParentElement, Render, ScrollHandle, Styled, Window, div, px,
};
use serde_json::{Value, json};

#[test]
#[ignore = "the window the other tests start"]
fn the_page() {
    serve("choices::the_page", |_, cx| {
        cx.observe_keystrokes(|page: &mut Choices, event, _, cx| {
            if event.keystroke.key == "f9" {
                page.no_countries = !page.no_countries;
                cx.notify();
            }
        })
        .detach();
        Choices {
            km: 60.0,
            saved_km: 60.0,
            language: "en".to_owned(),
            country: "ES".to_owned(),
            order: "soon".to_owned(),
            ..Choices::default()
        }
    });
}

#[derive(Default)]
struct Choices {
    ticked: bool,
    on: bool,
    km: f64,
    /// The distance once the slider was let go.
    saved_km: f64,
    order: String,
    language: String,
    country: String,
    /// F9 greys the countries out, and brings them back.
    no_countries: bool,
    /// What the menus did.
    done: Vec<&'static str>,
    scroll: ScrollHandle,
}

impl Inspect for Choices {
    fn inspect(&self, _: &Window, _: &App) -> Value {
        json!({
            "ticked": self.ticked, "on": self.on, "km": self.km, "saved_km": self.saved_km,
            "no_countries": self.no_countries, "order": self.order, "language": self.language, "country": self.country,
            "done": self.done,
        })
    }
}

impl Choices {
    fn ticks(&self, cx: &Context<Self>) -> Div {
        let works = Checkbox::new("tick", t("settings.alerts.new_events"), self.ticked).on_change(
            cx.listener(|page, asked, _, cx| {
                page.ticked = *asked;
                cx.notify();
            }),
        );
        let words = t("settings.alerts.changes");
        let state =
            |id: &'static str, ticked| Checkbox::new(id, words.clone(), false).ticked(ticked);
        let ticks = [
            any(works),
            any(state("tick-partly", Ticked::Partly)),
            any(state("tick-off", Ticked::Yes).enabled(false)),
        ];
        let works = Switch::new("switch", t("settings.system.start_at_logon"), self.on).on_change(
            cx.listener(|page, asked, _, cx| {
                page.on = *asked;
                cx.notify();
            }),
        );
        let words = t("settings.channels.toast");
        let switches = [
            any(works),
            any(Switch::new("switch-on", words.clone(), true)),
            any(Switch::new("switch-off", words, true).enabled(false)),
        ];
        specimens("Checkboxes and switches", cx)
            .child(line(ticks).gap_4())
            .child(line(switches).gap_4())
    }

    fn sliders(&self, cx: &Context<Self>) -> Div {
        let slider = Slider::new("slider", self.km, 10.0..=200.0)
            .step(10.0)
            .on_change(cx.listener(|page, km, _, cx| {
                page.km = *km;
                cx.notify();
            }))
            .on_release(cx.listener(|page, km, _, cx| {
                page.saved_km = *km;
                cx.notify();
            }));
        let wide = |slider| any(div().w(px(260.0)).child(slider));
        let off = Slider::new("slider-off", 120.0, 10.0..=200.0).enabled(false);
        let km = div()
            .w(px(170.0))
            .child(t_with("stores.radius", &[("km", &self.km)]));
        specimens("Sliders", cx).child(line([wide(slider), any(km), wide(off)]).gap_4())
    }

    fn segments(&self, cx: &Context<Self>) -> Div {
        let orders = || {
            vec![
                Choice::new("soon", t("events.order_soon")),
                Choice::new("published", t("events.order_published")),
            ]
        };
        let works = Segmented::new("segments", orders(), self.order.clone()).on_pick(cx.listener(
            |page, key: &str, _, cx| {
                key.clone_into(&mut page.order);
                cx.notify();
            },
        ));
        let off = Segmented::new("segments-off", orders(), "soon").enabled(false);
        specimens("Segments", cx).child(line([any(works), any(off)]))
    }

    fn dropdowns(&self, cx: &Context<Self>) -> Div {
        let flag_of = |code: &str| {
            FLAGS
                .iter()
                .find(|(of, _)| *of == code)
                .map(|(_, flag)| *flag)
        };
        let languages = LANGUAGES
            .iter()
            .map(|(code, name)| Choice::new(*code, *name).flag(flag_of(code).unwrap_or_default()));
        let language = Dropdown::new("language", languages.collect(), self.language.clone())
            .label(t("settings.language.label"))
            .width(230.0)
            .on_pick(cx.listener(|page, key: &str, _, cx| {
                key.clone_into(&mut page.language);
                cx.notify();
            }));
        let countries = PHONE_COUNTRIES.iter().map(|country| {
            let choice = Choice::new(country.code, country.name).flag(country.code);
            choice.note(country.dial_code())
        });
        let country = Dropdown::new("country", countries.collect(), self.country.clone())
            .label(t("players.phone_country"))
            .width(230.0)
            .searchable(t("events.no_match"))
            .search_hint(t("players.search_country"))
            .enabled(!self.no_countries)
            .on_pick(cx.listener(|page, key: &str, _, cx| {
                key.clone_into(&mut page.country);
                cx.notify();
            }));
        let only = vec![Choice::new("", t("settings.system.browser_default"))];
        let off = Dropdown::new("dropdown-off", only, "")
            .label(t("settings.system.browser"))
            .tooltip(t("settings.system.browser"))
            .enabled(false);
        specimens("Dropdowns", cx).child(line([any(language), any(country), any(off)]).items_end())
    }

    fn menus(cx: &Context<Self>) -> Div {
        let items = |of: &'static str| {
            let does = |name| {
                cx.listener(move |page: &mut Self, _: &gpui::ClickEvent, _, cx| {
                    page.done.push(name);
                    cx.notify();
                })
            };
            let (first, second) = match of {
                "button" => ("button-map", "button-delete"),
                _ => ("right-map", "right-delete"),
            };
            vec![
                MenuItem::new("map", t("card.map"), does(first)).icon(Icon::MapOutlined),
                MenuItem::new("delete", t("players.delete_menu"), does(second))
                    .icon(Icon::DeleteOutline),
            ]
        };
        let button = MenuButton::new("menu", t("players.more_actions"), items("button"));
        let place = panel(cx).w(px(300.0)).child(t("stores.details_tip"));
        let right = right_click_menu("right", place, items("right"));
        specimens("Menus", cx).child(line([any(button), any(right)]))
    }
}

impl Render for Choices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = vec![
            self.ticks(cx),
            self.sliders(cx),
            self.segments(cx),
            self.dropdowns(cx),
            Self::menus(cx),
        ];
        page(&self.scroll, parts)
    }
}

fn open() -> Harness {
    Harness::page("choices::the_page")
}

fn shows(app: &Harness, what: &str, value: &Value) {
    app.wait_for(what, |state| state.page()[what] == *value);
}

#[test]
fn rendered_choices_in_every_state() {
    let app = open();
    assert_every_look(&app, "choices");
    app.close();
}

#[test]
fn rendered_a_tick_and_a_switch_ask_for_the_other_state() {
    let app = open();
    for asked in [true, false] {
        app.click("tick");
        shows(&app, "ticked", &json!(asked));
        app.click("switch");
        shows(&app, "on", &json!(asked));
    }
    app.click("switch-off");
    app.click("segments-published");
    shows(&app, "order", &json!("published"));
    app.close();
}

#[test]
fn rendered_a_slider_follows_the_drag_and_saves_where_it_is_let_go() {
    let app = open();
    let place = app.state().whole("slider").expect("drawn");
    let (left, middle) = (place.left, place.top + place.height / 2.0);
    let at = |part: f64| (left + 8.0 + (place.width - 16.0) * part, middle);
    app.drag(at(0.3), at(1.0));
    shows(&app, "saved_km", &json!(200.0));
    shows(&app, "km", &json!(200.0));
    app.click_at(at(0.0));
    shows(&app, "saved_km", &json!(10.0));
    app.press(Key::Right);
    shows(&app, "saved_km", &json!(20.0));
    app.press(Key::End);
    shows(&app, "saved_km", &json!(200.0));
    app.close();
}

#[test]
fn rendered_a_dropdown_picks_by_click_and_by_key_and_closes() {
    let app = open();
    app.click("language");
    app.wait_for("the list", |state| state.visible("language-ja").is_some());
    assert_every_look(&app, "dropdown_open");
    app.click("language-ja");
    shows(&app, "language", &json!("ja"));
    app.wait_for("it closed", |state| state.whole("language-ja").is_none());
    app.click("language");
    app.wait_for("the list", |state| state.visible("language-en").is_some());
    app.press(Key::Down); // from the last one round to the first
    app.press(Key::Down);
    app.press(Key::Enter);
    shows(&app, "language", &json!("es"));
    app.wait_for("it closed", |state| state.whole("language-en").is_none());
    app.click("language");
    app.wait_for("the list", |state| state.visible("language-en").is_some());
    app.press(Key::Escape);
    let state = app.wait_for("it closed", |state| state.whole("language-en").is_none());
    assert_eq!(state.page()["language"], "es");
    app.close();
}

#[test]
fn rendered_a_click_elsewhere_or_on_the_control_closes_the_list() {
    let app = open();
    let opened = |app: &Harness| {
        app.click("language");
        app.wait_for("the list", |state| state.visible("language-en").is_some());
    };
    let closed = |app: &Harness| {
        app.wait_for("it closed", |state| state.whole("language-en").is_none());
    };
    opened(&app);
    app.click_at((1150.0, 800.0));
    closed(&app);
    opened(&app);
    app.click("language");
    closed(&app);
    app.close();
}

#[test]
fn rendered_a_searched_list_finds_by_name_and_note() {
    let app = open();
    app.click("country");
    app.wait_for("the list", |state| state.visible("country-ES").is_some());
    app.type_text("portu");
    app.wait_for("Portugal alone", |state| {
        state.visible("country-PT").is_some() && state.whole("country-ES").is_none()
    });
    assert_every_look(&app, "searched");
    app.press(Key::Enter);
    shows(&app, "country", &json!("PT"));
    app.wait_for("it closed", |state| state.whole("country-PT").is_none());
    app.click("country");
    app.wait_for("the list", |state| state.whole("country-PT").is_some());
    app.type_text("+34 nowhere");
    app.wait_for("nothing", |state| state.whole("country-PT").is_none());
    app.press(Key::Enter); // picks nothing
    app.press(Key::Escape);
    let state = app.wait_for("it closed", |state| state.whole("country-search").is_none());
    assert_eq!(state.page()["country"], "PT");
    app.close();
}

fn countries_drawn(state: &State) -> usize {
    let names = state.names().into_iter();
    let countries = names.filter(|name| {
        let code = name.strip_prefix("country-");
        code.is_some_and(|code| code.len() == 2)
    });
    countries.count()
}

/// Every one of the 240 countries was laid out on every frame, and nothing said that the list goes on.
#[test]
fn regression_a_long_list_draws_only_what_is_in_sight_and_has_a_bar() {
    let app = open();
    app.click("country");
    let state = app.wait_for("the list", |state| state.visible("country-ES").is_some());
    assert!((8..14).contains(&countries_drawn(&state)), "{state:?}");
    assert_every_look(&app, "long_list");
    for _ in 0..20 {
        app.press(Key::Down);
    }
    app.press(Key::Enter);
    let spain = PHONE_COUNTRIES
        .iter()
        .position(|country| country.code == "ES");
    let reached = (spain.expect("Spain") + 20) % PHONE_COUNTRIES.len();
    shows(&app, "country", &json!(PHONE_COUNTRIES[reached].code));
    app.click("country");
    let state = app.wait_for("the list", |state| state.whole("country-list").is_some());
    let (list, last) = (
        state.whole("country-list").expect("drawn"),
        PHONE_COUNTRIES[PHONE_COUNTRIES.len() - 1].code,
    );
    let bar = list.left + list.width - 11.0;
    let thumb = (0..40)
        .map(|step| list.top + 50.0 + f64::from(step) * 8.0)
        .map(|y| (bar, y));
    for grip in thumb {
        // The thumb is somewhere along the bar: elsewhere a drag does nothing.
        app.drag(grip, (bar, list.top + list.height + 60.0));
    }
    app.wait_for("the last country", |state| {
        state.visible(&format!("country-{last}")).is_some()
    });
    app.close();
}

/// A refresh that leaves nothing to pick greys the dropdown out; the list only went out of sight, and came back over the
/// page by itself with the next refresh.
#[test]
fn regression_a_list_whose_dropdown_is_greyed_out_stays_closed_when_it_comes_back() {
    let app = open();
    let closed = |state: &State| state.whole("country-list").is_none();
    app.click("country");
    app.wait_for("the list", |state| !closed(state));
    for greyed_out in [true, false] {
        app.shortcut("f9");
        let state = app.wait_for("the refresh", |state| {
            state.page()["no_countries"] == greyed_out
        });
        assert!(closed(&state), "{state:?}");
    }
    app.click("country");
    app.wait_for("the list", |state| !closed(state));
    app.close();
}

/// Only the picked row had a check mark's room, so its note stood left of every other one.
#[test]
fn regression_the_notes_of_a_list_line_up_whichever_row_is_picked() {
    let app = open();
    app.click("country");
    let state = app.wait_for("the list", |state| state.visible("country-ES").is_some());
    let ends = state.names().into_iter().filter_map(|name| {
        let note = name.strip_prefix("country-")?.strip_suffix("-note")?;
        let place = state.whole(name).expect("drawn");
        Some((note.to_owned(), place.left + place.width))
    });
    let ends: Vec<_> = ends.collect();
    assert!(ends.iter().any(|(code, _)| code == "ES") && ends.len() > 5);
    assert!(
        ends.iter().all(|(_, end)| (end - ends[0].1).abs() < 0.5),
        "{ends:?}"
    );
    app.close();
}

/// While an input method composes, gpui keeps a key's press from the app but not its release: the Enter that ends a
/// composition picked the first row and closed the list.
#[test]
fn regression_a_key_that_only_comes_up_picks_nothing() {
    let app = open();
    app.click("country");
    app.wait_for("the list", |state| state.visible("country-ES").is_some());
    app.type_text("jap");
    app.wait_for("Japan", |state| state.visible("country-JP").is_some());
    app.only_up(Key::Enter);
    app.type_text("an");
    app.wait_for("what is typed after it", |state| {
        state.page()["country"] == "ES" && state.visible("country-JP").is_some()
    });
    app.press(Key::Enter);
    shows(&app, "country", &json!("JP"));
    app.close();
}

/// The list was 2 px narrower than its control, and a press on the control's edge closed and opened it again.
#[test]
fn regression_an_open_list_lines_up_with_its_control() {
    let app = open();
    app.click("language");
    let state = app.wait_for("the list", |state| state.whole("language-list").is_some());
    let place = |name: &str| state.whole(name).expect("drawn");
    let (control, list) = (place("language"), place("language-list"));
    assert_eq!((list.left, list.width), (control.left, control.width));
    app.click_at((control.left, control.centre().1));
    app.click("tick");
    let state = app.wait_for("the tick", |state| state.page()["ticked"] == true);
    assert!(state.whole("language-list").is_none(), "{state:?}");
    app.close();
}

#[test]
fn rendered_a_menu_opens_behind_its_button_and_under_the_pointer() {
    let app = open();
    app.click("menu");
    app.wait_for("the menu", |state| state.visible("menu-delete").is_some());
    app.click("menu-delete");
    shows(&app, "done", &json!(["button-delete"]));
    app.right_click("right");
    let state = app.wait_for("the menu", |state| state.visible("right-map").is_some());
    let (menu, place) = (state.visible("right-map"), state.visible("right"));
    let (menu, place) = (menu.expect("seen"), place.expect("seen"));
    assert!(
        (menu.left - place.centre().0).abs() < 20.0,
        "{menu:?} {place:?}"
    );
    assert_every_look(&app, "menu");
    app.click("right-map");
    shows(&app, "done", &json!(["button-delete", "right-map"]));
    app.close();
}
