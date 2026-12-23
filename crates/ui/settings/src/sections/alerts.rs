/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:19.431217
+ Revised: 	2026/12/21 21:08:27.318736
*/

//! What alerts: the tournament and store event types, a switch for each kind of news, and the timings.

use crate::{
    Services,
    kept::{Kept, Number},
    layout::{NUMBER, chips, fields, slug, switch_grid},
};
use bounty_board_core::{
    events::TOURNAMENT_TYPES, store_event_kinds::ALL_STORE_EVENT_KINDS, words::words,
};
use bounty_board_i18n::t;
use bounty_board_settings::{AlertSwitch, Settings, choices::toggle_choice};
use bounty_board_ui_shared::{
    Located,
    controls::{Chip, Switch, section},
    settings::save,
};
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Render, Window, div};

/// The two lists of types that alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Types {
    Tournaments,
    StoreEvents,
}

impl Types {
    fn chosen(self, settings: &Settings) -> &[String] {
        match self {
            Self::Tournaments => &settings.alerts.tournament_types,
            Self::StoreEvents => &settings.stores.alert_kinds,
        }
    }

    fn setting(self, settings: &mut Settings) -> &mut Vec<String> {
        match self {
            Self::Tournaments => &mut settings.alerts.tournament_types,
            Self::StoreEvents => &mut settings.stores.alert_kinds,
        }
    }

    fn all(self) -> &'static [&'static str] {
        match self {
            Self::Tournaments => &TOURNAMENT_TYPES,
            Self::StoreEvents => &ALL_STORE_EVENT_KINDS,
        }
    }

    fn shown(self, option: &str) -> String {
        match self {
            Self::Tournaments => option.to_owned(),
            Self::StoreEvents => words().store_kind(option),
        }
    }

    fn id(self, option: &str) -> String {
        let list = match self {
            Self::Tournaments => "tournament",
            Self::StoreEvents => "store-event",
        };
        format!("alerts-{list}-{}", slug(option))
    }
}

/// A field, its label's key and its unit's.
struct Timing {
    field: Kept,
    label: &'static str,
    unit: &'static str,
}

pub(crate) struct Alerts {
    services: Services,
    timings: [Timing; 4],
}

impl Alerts {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let timings = timings().map(|(number, label, unit)| Timing {
            field: Kept::number(number, &services.settings, window, cx),
            label,
            unit,
        });
        Self { services, timings }
    }

    /// The fields of the reminders, the registration lead and the check interval, in the order they are drawn.
    #[cfg(test)]
    pub fn timing_fields(&self) -> [&Kept; 4] {
        self.timings.each_ref().map(|timing| &timing.field)
    }

    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        for timing in &mut self.timings {
            timing.field.show_saved(cx);
        }
        cx.notify();
    }

    /// A click on a type's chip; a refused change is told, and the chip stays.
    pub fn toggle_type(&mut self, types: Types, option: &str, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(
            settings,
            |settings| toggle_choice(types.setting(settings), option),
            cx,
        );
        cx.notify();
    }

    pub fn switch(&mut self, which: AlertSwitch, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let change = |settings: &mut Settings| *which.setting(&mut settings.alerts) = *on;
        let _told = save(settings, change, cx);
        cx.notify();
    }

    fn types(&self, types: Types, cx: &Context<Self>) -> Div {
        let settings = self.services.settings.current();
        let chosen = types.chosen(&settings);
        let chip = |option: &&'static str| {
            let option = *option;
            let chip = Chip::new(types.id(option), types.shown(option));
            chip.picked(chosen.iter().any(|one| one == option))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_type(types, option, cx)))
                .into_any_element()
        };
        chips(types.all().iter().map(chip))
    }

    fn switches(&self, cx: &Context<Self>) -> Vec<Switch> {
        let alerts = &self.services.settings.current().alerts;
        let switch = |which: AlertSwitch| {
            let name = which.name();
            let label = t(&format!("settings.alerts.{name}"));
            Switch::new(format!("alert-{name}"), label, which.is_on(alerts))
                .on_change(cx.listener(move |this, on, _, cx| this.switch(which, on, cx)))
        };
        AlertSwitch::ALL.map(switch).into()
    }

    fn numbers(&self, cx: &Context<Self>) -> Div {
        let drawn = |timing: &Timing| -> AnyElement {
            let field = timing.field.drawn(cx);
            let field = field.label(t(timing.label)).suffix(t(timing.unit));
            field.width(NUMBER).into_any_element()
        };
        fields(self.timings.iter().map(drawn))
    }
}

/// Each with its label's key and its unit's.
fn timings() -> [(Number, &'static str, &'static str); 4] {
    let remind = Number {
        id: "alerts-remind",
        range: 0..=90,
        read: |settings| settings.remind_days_before,
        write: |settings, days| settings.remind_days_before = days,
    };
    let release = Number {
        id: "alerts-release-remind",
        range: 0..=30,
        read: |settings| settings.release_remind_days_before,
        write: |settings, days| settings.release_remind_days_before = days,
    };
    let heads_up = Number {
        id: "alerts-heads-up",
        range: 0..=1440,
        read: |settings| settings.registration_lead_minutes,
        write: |settings, minutes| settings.registration_lead_minutes = minutes,
    };
    let every = Number {
        id: "alerts-check-every",
        range: 1..=48,
        read: |settings| settings.check_interval_hours,
        write: |settings, hours| settings.check_interval_hours = hours,
    };
    let release_label = "settings.alerts.release_remind_before";
    [
        (remind, "settings.remind_before", "unit.days"),
        (release, release_label, "unit.days"),
        (heads_up, "settings.alerts.heads_up", "unit.min"),
        (every, "settings.alerts.check_every", "unit.hours"),
    ]
}

impl Render for Alerts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            &t("settings.alerts.title"),
            Some(t("settings.alerts.note")),
            cx,
        )
        .child(div().child(t("settings.alerts.types")))
        .child(self.types(Types::Tournaments, cx))
        .child(div().child(t("settings.alerts.store_types")))
        .child(self.types(Types::StoreEvents, cx))
        .child(switch_grid(self.switches(cx), window))
        .child(self.numbers(cx))
        .located("settings-alerts")
    }
}
