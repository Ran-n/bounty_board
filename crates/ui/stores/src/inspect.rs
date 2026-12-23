/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:30.452236
+ Revised: 	2026/12/21 05:08:37.317799
*/

//! What the tab says of itself to the UI tests: what a person reads on it.

use crate::{
    StoresTab,
    arrange::Row,
    draw::{card_shown, kind_label, registered_words, store_website, words},
    radius::LABEL_WIDTH,
};
use bounty_board_check::{
    StoreEventView,
    store_list::{Label, StoreRow, alert_note, store_events, store_summary},
};
use bounty_board_core::{clock::local_date, option_filter::Toggle};
use bounty_board_i18n::{shared, t};
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Value, json};

fn labels(labels: &[Label]) -> Value {
    let told = |label: &Label| json!([label.text, format!("{:?}", label.look), label.hint]);
    labels.iter().map(told).collect()
}

impl StoresTab {
    /// The rows as shown: a day's title, `card <id>`, `store` for the page's head.
    fn told_rows(&self) -> Vec<String> {
        let today = local_date(self.services.cards.clock.now());
        let told = |row: &Row| match row {
            StoreRow::Header => "store".to_owned(),
            StoreRow::Day(day) => words().day_title(*day, today).to_uppercase(),
            StoreRow::PastEvents => t("stores.past_events").to_uppercase(),
            StoreRow::NoneUpcoming => t("stores.none_upcoming"),
            StoreRow::Card(view) => format!("card {}", view.event.id),
        };
        self.arranged.rows.iter().map(told).collect()
    }

    /// A card as a person reads it.
    fn told_card(&self, view: &StoreEventView, cx: &App) -> Value {
        let (event, words) = (&view.event, words());
        let now = self.services.cards.clock.now();
        let remind = self
            .services
            .cards
            .settings
            .current()
            .stores
            .remind_days_before;
        let lead = words.lead_badges(view, (now, local_date(now)), remind);
        let distance: Vec<Label> = words.distance_badge(view.distance_km).into_iter().collect();
        let (store, drawn) = (self.store_shown(view), card_shown(view, now));
        let history = self.history_shown(event.id);
        let lines = history.map(|history| {
            let lines = history.iter().map(|(at, change)| {
                format!(
                    "{}  {}",
                    bounty_board_core::words::words().local_stamp(*at),
                    change_line(change)
                )
            });
            lines.collect::<Vec<_>>()
        });
        json!({
            "store": store.name, "favourite": store.star,
            "when": format!("{} · {}", words.starts(event), event.series), "starts": words.starts(event),
            "address": event.address, "month": words.month(event), "day": event.starts_at.day(),
            "lead": labels(&lead), "distance": labels(&distance),
            "website": store.website.is_some(), "history_button": drawn.history.then(|| self.history_words(event.id)), "tcg_plus": drawn.tcg_plus,
            "history": lines,
            "entry": self.entries.read(cx).told(view, now),
            "details": self.details.read(cx).told(view),
            "faded": drawn.faded,
        })
    }

    fn told_store(&self) -> Value {
        let Some(id) = self.list.open_store else {
            return Value::Null;
        };
        let own = store_events(&self.views, id);
        let now = self.services.cards.clock.now();
        let (Some(first), Some(summary)) = (own.first(), store_summary(&own, now)) else {
            return Value::Null;
        };
        let words = words();
        let stores = &self.services.cards.settings.current().stores;
        let favourite = if first.favourite {
            t("stores.favourite")
        } else {
            t("stores.add_favourite")
        };
        json!({
            "id": id, "name": first.event.store_name, "addresses": summary.addresses,
            "facts": labels(&words.store_facts(&summary)), "alerts": words.alert_note(&alert_note(stores, first)),
            "favourite": favourite, "website": store_website(first).is_some(),
        })
    }

    fn told_filters(&self, window: &Window, cx: &App) -> Value {
        let filter = &self.list.types;
        let row = |toggle: Toggle<'_>, text: String| {
            let count = self.arranged.counts.get(toggle.key());
            json!([text, count, format!("{:?}", filter.ticked(toggle))])
        };
        let options = filter.options().iter();
        let rows = std::iter::once(row(Toggle::All, t("filter.all")))
            .chain(options.map(|kind| row(Toggle::Option(kind), kind_label(kind))));
        let registered = &self.list.registered;
        let words = registered_words();
        let offered = registered.options(&words.everything, &words.anyone);
        let tip = if registered.has_players() {
            words.tooltip
        } else {
            words.needs_players
        };
        json!({
            "query": self.search.read(cx).text(), "searching": self.search.read(cx).is_focused(window),
            "favourites_only": self.list.favourites_only, "show_past": self.list.show_past,
            "types": {
                "button": t_with_title(filter.summary(shared(), kind_label)),
                "rows": rows.collect::<Vec<_>>(), "picked": filter.saved(),
            },
            "registered": {
                "value": registered.value(), "options": offered.into_iter().map(|(_, text)| text).collect::<Vec<_>>(),
                "enabled": registered.has_players(), "tip": tip,
            },
        })
    }

    fn told_radius(&self) -> Value {
        let (slider, words) = (&self.slider, words());
        let settings = self.services.cards.settings.current();
        json!({
            "km": slider.km(), "label": words.radius(slider.km()), "steps": slider.steps(),
            "reset": !slider.is_on_settings(&settings), "reset_tip": words.radius_reset(settings.stores.radius_km),
            "label_width": LABEL_WIDTH,
        })
    }
}

/// "Type: All", as the type menu's button says.
fn t_with_title(value: String) -> String {
    bounty_board_i18n::t_with(
        "filter.titled",
        &[("title", &t("filter.type")), ("value", &value)],
    )
}

fn change_line(change: &bounty_board_core::events::FieldChange) -> String {
    bounty_board_alerts::text::AlertText::shared().change_line(change)
}

impl Inspect for StoresTab {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let cards = self.arranged.rows.iter().filter_map(|row| match row {
            StoreRow::Card(view) => Some((view.event.id.to_string(), self.told_card(view, cx))),
            _ => None,
        });
        let nothing = self
            .arranged
            .nothing
            .map(|nothing| words().nothing(nothing));
        json!({
            "loaded": self.loader.loaded(),
            "filters_shown": self.filters_shown(),
            "filters": self.told_filters(window, cx),
            "radius": self.told_radius(),
            "searching_tcg_plus": self.searching.then(|| t("stores.searching")),
            "count": self.loader.loaded().then(|| words().count(self.arranged.shown, self.views.len())),
            "nothing": nothing,
            "rows": self.told_rows(),
            "cards": cards.collect::<serde_json::Map<String, Value>>(),
            "store": self.told_store(),
            "open_store": self.list.open_store,
        })
    }
}
