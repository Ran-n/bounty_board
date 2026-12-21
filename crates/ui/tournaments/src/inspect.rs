/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.565755
+ Revised: 	2026/12/21 05:08:37.448887
*/

//! What the tab says of itself to the UI tests.

use crate::TournamentsTab;
use bounty_board_check::{
    MonthRow, RegionalView, date_block_words, is_faded, month_title, regional_badges,
};
use bounty_board_core::{
    option_filter::Toggle,
    words::{price_label, words},
};
use bounty_board_events::prizes::unmatched;
use bounty_board_i18n::t;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

impl TournamentsTab {
    /// The month titles in their order, each followed by its cards' cities.
    fn told_months(&self) -> Vec<(String, Vec<String>)> {
        let mut months: Vec<(String, Vec<String>)> = Vec::new();
        for row in self.rows.iter() {
            match *row {
                MonthRow::Title(at) => months.push((
                    self.shown.get(at).map(month_title).unwrap_or_default(),
                    Vec::new(),
                )),
                MonthRow::Card(at) => {
                    let city = self
                        .shown
                        .get(at)
                        .map(RegionalView::city)
                        .unwrap_or_default();
                    months
                        .last_mut()
                        .into_iter()
                        .for_each(|(_, cities)| cities.push(city.clone()));
                }
            }
        }
        months
    }

    /// What a card shows beside its place: its badges, who is going, its buttons and open panels.
    fn told_card(&self, view: &RegionalView, cx: &App) -> Value {
        let now = self.services.clock.now();
        let remind = self.services.settings.current().remind_days_before;
        let said = words();
        let mut badges: Vec<String> = regional_badges(view, (now, self.today()), remind)
            .iter()
            .map(|badge| badge.words(&said).0)
            .collect();
        badges.extend(price_label(view.price.as_ref()).map(|price| t_entry(&price)));
        badges.extend(words().distance(view.distance_km));
        let going = self.panels.read(cx).going(view.id, &view.going);
        let mut told = json!({
            "city": view.city(),
            "day": date_block_words(bounty_board_i18n::shared(), view),
            "badges": badges,
            "going": self.going_names(&going),
            "going_read": self.going_names(&view.going),
            "register": view.removed_at.is_none(),
            "calendar": view.span.is_some(),
            "history": view.last_changed_at.map(|_| {
                t(if self.history_of(view.id).is_some() { "card.hide_history" } else { "card.history" })
            }),
            "history_lines": self.history_of(view.id).map(<[_]>::len),
            "faded": is_faded(view, self.today()),
            "struck": view.removed_at.is_some(),
            "note": (!view.regional.registration_note.is_empty()).then(|| view.regional.registration_note.clone()),
        });
        for (key, value) in self.told_panels(view, cx) {
            told[key] = value;
        }
        told
    }

    /// The saved players among `going`, listed as the going line says them; `None` for nobody.
    fn going_names(&self, going: &BTreeSet<i64>) -> Option<String> {
        let names: Vec<String> = self
            .players
            .iter()
            .filter(|player| player.id.is_some_and(|id| going.contains(&id)))
            .map(bounty_board_players::Player::handle)
            .collect();
        (!names.is_empty()).then(|| words().listed(names))
    }

    /// The prizes and the players' strip: whether each is open, what their buttons say, and in the strip, whether each
    /// player's chip is drawn picked (going), by handle.
    fn told_panels(&self, view: &RegionalView, cx: &App) -> Map<String, Value> {
        let panels = self.panels.read(cx);
        let (prizes, players) = (panels.prizes_open(view.id), panels.players_open(view.id));
        let going = panels.going(view.id, &view.going);
        let strip: Map<String, Value> = self
            .players
            .iter()
            .filter_map(|player| Some((player.handle(), json!(going.contains(&player.id?)))))
            .collect();
        let said = |open: bool, (shut, opened): (&str, &str)| t(if open { opened } else { shut });
        let told = [
            ("prizes", json!(prizes)),
            (
                "prizes_button",
                json!(said(prizes, ("card.prizes", "card.hide_prizes"))),
            ),
            ("prize_words", json!(prizes.then(|| prize_words(view)))),
            ("players", json!(players)),
            (
                "going_button",
                json!(said(players, ("card.going", "card.hide_going"))),
            ),
            ("strip", json!(players.then_some(strip))),
            (
                "strip_note",
                json!((players && self.players.is_empty()).then(|| t("players.strip.none"))),
            ),
        ];
        told.into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect()
    }

    fn told_filters(&self, window: &Window, cx: &App) -> Value {
        let regions = &self.filters.regions;
        let chips: Map<String, Value> = regions
            .offered()
            .iter()
            .map(|region| (region.clone(), json!(regions.is_on(Toggle::Option(region)))))
            .collect();
        let going = self
            .filters
            .going
            .options(&t("going.filter.all"), &t("going.filter.anyone"));
        let (going_keys, going_texts): (Vec<String>, Vec<String>) = going.into_iter().unzip();
        let home = self.distance_works();
        let loaded = self.loader.loaded();
        let going_hint = if self.filters.going.has_players() {
            "going.filter.tip"
        } else {
            "going.filter.needs_players"
        };
        json!({
            "query": self.search.read(cx).text(),
            "searching": self.search.read(cx).is_focused(window),
            "regions": chips,
            "all_regions": regions.is_on(Toggle::All),
            "types": self.filters.types.options(),
            "picked_types": self.filters.types.saved(),
            "past": self.filters.show_past,
            "removed": self.filters.show_removed,
            "distance": self.filters.distance,
            "distance_enabled": home,
            "distance_hint": (!home).then(|| t("tournaments.distance_needs_home")),
            "going": self.filters.going.value(),
            "going_keys": going_keys,
            "going_options": going_texts,
            "going_enabled": !loaded || self.filters.going.has_players(),
            "going_hint": loaded.then(|| t(going_hint)),
        })
    }
}

/// The words of an open prize table, as it lists them: each tier, champion first, with its prizes, then "More
/// pictures" and the captions of those no prize claimed.
fn prize_words(view: &RegionalView) -> Vec<String> {
    let tiers = view.prizes.iter().rev();
    let mut said: Vec<String> = tiers
        .flat_map(|tier| std::iter::once(tier.label.clone()).chain(tier.items.iter().cloned()))
        .collect();
    let extra = unmatched(&view.prizes, &view.prize_pictures);
    if !extra.is_empty() {
        said.push(t("prizes.more_pictures"));
        said.extend(extra.iter().map(|picture| picture.caption.clone()));
    }
    said
}

/// "€40 entry".
fn t_entry(price: &str) -> String {
    bounty_board_i18n::t_with("badge.entry", &[("price", &price)])
}

impl Inspect for TournamentsTab {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let cards: Map<String, Value> = self
            .shown
            .iter()
            .map(|view| (view.id.to_string(), self.told_card(view, cx)))
            .collect();
        json!({
            "loaded": self.loader.loaded(),
            "filters": self.told_filters(window, cx),
            "months": self.told_months(),
            "cards": cards,
            "count": self.loader.loaded().then(|| self.count_text()),
            "nothing": (self.loader.loaded() && self.rows.is_empty()).then(|| self.nothing_shown()),
        })
    }
}
