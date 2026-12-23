/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:26.368536
+ Revised: 	2026/12/21 00:28:46.320445
*/

//! The store events: whether they are looked up, how far around home, and the favourite stores. Which of their types
//! alert is under Alerts. A new search radius is the Stores tab's again too, which can list another for a while.

use crate::{
    Services,
    kept::{Kept, Number},
    layout::{NUMBER, chips, fields, note_by_words},
};
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::{MAX_STORE_RADIUS_KM, Settings};
use bounty_board_ui_shared::{
    Icon, Loader, Located, Role,
    controls::{Clamped, IconButton, Switch, section, tip},
    favourites::toggle_favourite_store,
    icon,
    settings::{Saved, save},
    style::{SMALL, row},
    theme,
};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use std::{collections::BTreeMap, sync::Arc};

type Names = BTreeMap<i64, String>;

const FAVOURITE_HEIGHT: f32 = 34.0;

pub(crate) struct Stores {
    services: Services,
    numbers: [Kept; 3],
    /// The favourites' names as last read. The chips show at once with these, and the names read later replace them.
    names: Names,
    reading: Loader<Self, (), Names>,
}

impl Stores {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let numbers = numbers().map(|number| Kept::number(number, &services.settings, window, cx));
        let data = Arc::clone(&services.data);
        let reading = Loader::new(
            "the favourite stores",
            move |()| data.store_names(),
            |stores: &mut Self, names, cx| {
                stores.names = names;
                cx.notify();
            },
        );
        Self {
            services,
            numbers,
            names: Names::new(),
            reading,
        }
    }

    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        for number in &mut self.numbers {
            number.show_saved(cx);
        }
        if !self.favourites().is_empty() {
            self.reading.request((), cx);
        }
        cx.notify();
    }

    fn favourites(&self) -> Vec<i64> {
        let settings = self.services.settings.current();
        settings.stores.favourite_stores.clone()
    }

    pub fn switch(&mut self, on: &bool, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(settings, |settings| settings.stores.enabled = *on, cx);
        cx.notify();
    }

    pub fn remove_favourite(&mut self, store_id: i64, cx: &mut Context<Self>) {
        let data = Arc::clone(&self.services.data);
        let removed = toggle_favourite_store(store_id, |id| data.toggle_favourite(id), cx);
        if removed == Saved::Yes {
            cx.notify();
        }
    }

    fn name_of(&self, store_id: i64) -> String {
        let name = self.names.get(&store_id).filter(|name| !name.is_empty());
        name.cloned()
            .unwrap_or_else(|| t_with("settings.stores.store_id", &[("id", &store_id)]))
    }

    fn favourite(&self, store_id: i64, cx: &Context<Self>) -> AnyElement {
        let palette = theme::active(cx);
        let name = self.name_of(store_id);
        let name = div()
            .id(SharedString::from(format!("favourite-{store_id}-name")))
            .min_w_0()
            .child(Clamped::new(name.clone(), 1))
            .tooltip(tip(name));
        let remove = IconButton::new(
            format!("favourite-{store_id}-remove"),
            Icon::Close,
            t("settings.stores.remove_favourite"),
        );
        let remove =
            remove.on_click(cx.listener(move |this, _, _, cx| this.remove_favourite(store_id, cx)));
        row()
            .h(px(FAVOURITE_HEIGHT))
            .max_w_full()
            .gap(px(6.0))
            .pl(px(10.0))
            .rounded(px(bounty_board_ui_shared::style::ROUND))
            .bg(palette.surface_high)
            .text_size(px(SMALL))
            .child(icon(Icon::Star, 16.0, palette.ink(Role::Accent)))
            .child(name)
            .child(remove)
            .located(format!("favourite-{store_id}"))
            .into_any_element()
    }

    fn favourites_drawn(&self, cx: &Context<Self>) -> Div {
        let favourites = self.favourites();
        if favourites.is_empty() {
            let none = note_by_words(&t("settings.stores.none"), cx);
            return div().child(none.located("stores-no-favourites"));
        }
        chips(
            favourites
                .into_iter()
                .map(|store_id| self.favourite(store_id, cx)),
        )
    }

    fn numbers_drawn(&self, cx: &Context<Self>) -> Div {
        let labels = [
            ("settings.stores.search_within", km()),
            ("settings.stores.alert_within", km()),
            ("settings.remind_before", t("unit.days")),
        ];
        let drawn = |(number, (label, unit)): (&Kept, (&str, String))| {
            let field = number.drawn(cx).label(t(label)).suffix(unit).width(NUMBER);
            field.into_any_element()
        };
        fields(self.numbers.iter().zip(labels).map(drawn))
    }
}

/// The unit alone: the number is in the field.
pub(crate) fn km() -> String {
    t_with("unit.km", &[("value", &"")]).trim().to_owned()
}

fn numbers() -> [Number; 3] {
    let search = Number {
        id: "stores-radius",
        range: 1..=MAX_STORE_RADIUS_KM,
        read: |settings| settings.stores.radius_km,
        write: save_radius,
    };
    let alert = Number {
        id: "stores-alert-radius",
        range: 0..=MAX_STORE_RADIUS_KM,
        read: |settings| settings.stores.alert_radius_km,
        write: |settings, km| settings.stores.alert_radius_km = km,
    };
    let remind = Number {
        id: "stores-remind",
        range: 0..=14,
        read: |settings| settings.stores.remind_days_before,
        write: |settings, days| settings.stores.remind_days_before = days,
    };
    [search, alert, remind]
}

/// The Stores tab follows the new default again.
fn save_radius(settings: &mut Settings, km: i64) {
    settings.stores.radius_km = km;
    settings.view.stores.radius_km = None;
}

impl Render for Stores {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.services.settings.current().stores.enabled;
        let switch = Switch::new("stores-enabled", t("settings.stores.enabled"), enabled)
            .on_change(cx.listener(|this, on, _, cx| this.switch(on, cx)));
        section(
            &t("settings.stores.title"),
            Some(t("settings.stores.note")),
            cx,
        )
        .child(div().flex().child(switch))
        .child(self.numbers_drawn(cx))
        .child(div().child(t("settings.stores.favourites")))
        .child(self.favourites_drawn(cx))
        .located("settings-stores")
    }
}

#[cfg(feature = "test-driver")]
impl Stores {
    pub fn told(&self) -> serde_json::Value {
        let names = self.favourites().into_iter().map(|id| self.name_of(id));
        names.collect()
    }

    /// The id of the number field the keyboard is in, if any.
    pub fn typing(&self, window: &Window, cx: &gpui::App) -> Option<&'static str> {
        let typed = self.numbers.iter().zip(numbers()).find(|(number, _)| {
            let input = number.field().read(cx).input().read(cx);
            input.is_focused(window)
        });
        typed.map(|(_, number)| number.id)
    }

    /// Why the numbers typed can't be taken.
    pub fn refused(&self, cx: &gpui::App) -> Vec<String> {
        let fields = self.numbers.iter().map(Kept::field);
        fields.filter_map(|field| field.read(cx).error()).collect()
    }
}

#[cfg(test)]
impl Stores {
    /// The search radius, the alert radius and the days before.
    pub fn numbers(&self) -> &[Kept; 3] {
        &self.numbers
    }
}
