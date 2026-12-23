/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.295410
+ Revised: 	2026/12/21 02:55:58.818270
*/

//! What the tab says of itself to the UI tests: what a person sees on it.

use crate::{
    MapTab,
    draw::{fill_name, pin_name},
};
use bounty_board_check::{RegionalView, StoreEventView};
use bounty_board_core::{
    clock::local_date,
    words::{price_label, words},
};
use bounty_board_i18n::{label, t_with};
use bounty_board_map::{Glyph, Pin, Shade, Side, store_places::event_day};
use bounty_board_players::Player;
use bounty_board_stores::page_words;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Value, json};

fn told_pin(pin: &Pin) -> Value {
    let glyph = match pin.glyph() {
        Glyph::Cup => "cup",
        Glyph::Shop => "shop",
    };
    let side = pin.label.as_ref().map(|_| match pin.side {
        Side::Right => "right",
        Side::Left => "left",
    });
    json!({
        "name": pin_name(pin.lead().ident),
        "label": pin.label,
        "side": side,
        "tooltip": pin.tooltip().join("\n"),
        "selected": pin.is_selected(),
        "glyph": glyph,
        "fill": fill_name(pin.fill()),
        "at": [pin.at.latitude, pin.at.longitude],
    })
}

/// Who of `players` is going, as the line says it.
fn going_words(players: &[Player], going: &std::collections::BTreeSet<i64>) -> Option<String> {
    let names: Vec<String> = players
        .iter()
        .filter(|player| player.id.is_some_and(|id| going.contains(&id)))
        .map(Player::handle)
        .collect();
    (!names.is_empty()).then(|| words().listed(names))
}

impl MapTab {
    fn told_tournament(&self, view: &RegionalView, cx: &App) -> Value {
        let today = local_date(self.services.clock.now());
        let price = price_label(view.price.as_ref())
            .map(|price| t_with("badge.entry", &[("price", &price)]));
        let badges: Vec<String> = [
            price,
            words().countdown(view.days_until(today)),
            words().distance(view.distance_km),
        ]
        .into_iter()
        .flatten()
        .collect();
        let panels = self.panels.read(cx);
        let prizes: Vec<String> = view
            .prizes
            .iter()
            .flat_map(|tier| tier.items.clone())
            .collect();
        json!({
            "id": view.id,
            "type": view.tournament.to_uppercase(),
            "when": format!("{} · {}", view.regional.date_text, label("region", &view.regional.region)),
            "organizer": view.regional.organizer,
            "venue": view.regional.venue,
            "badges": badges,
            "going": going_words(&self.players, &panels.going(view.id, &view.going)),
            "strip": panels.players_open(view.id).then(|| self.players.iter().map(Player::handle).collect::<Vec<_>>()),
            "prizes": panels.prizes_open(view.id).then_some(prizes),
        })
    }

    fn told_store_event(&self, view: &StoreEventView, cx: &App) -> Value {
        let (event, now) = (&view.event, self.services.clock.now());
        let details = self.details.read(cx);
        let page = details.count(event.id);
        let shown = page_words().card_badges(event, page.as_ref(), details.problem(event.id));
        let countdown = words().countdown(Some(view.days_until(local_date(now))));
        let mut badges: Vec<String> = countdown
            .into_iter()
            .chain(shown.into_iter().map(|badge| badge.text))
            .collect();
        if event.cancelled {
            badges.push(bounty_board_i18n::t("badge.cancelled"));
        }
        json!({
            "id": event.id,
            "when": event_day(event),
            "series": event.series,
            "badges": badges,
            "entry": self.entries.read(cx).told(view, now),
            "details": details.told(view),
        })
    }

    fn told_panel(&self, cx: &App) -> Value {
        if let Some(venues) = self.chooser_venues() {
            let rows: Vec<&str> = venues.iter().map(|venue| venue.summary.as_str()).collect();
            let title = bounty_board_i18n::tn(
                "map.shared_title",
                i64::try_from(rows.len()).unwrap_or(0),
                &[],
            );
            return json!({"kind": "chooser", "title": title, "rows": rows});
        }
        if let Some(store) = self.open_store() {
            let first = &store[0];
            let events: Vec<Value> = store
                .iter()
                .map(|view| self.told_store_event(view, cx))
                .collect();
            return json!({
                "kind": "store", "title": first.event.store_name, "address": first.event.address,
                "favourite": first.favourite, "distance": words().distance(first.distance_km),
                "website": (!first.event.store_link.is_empty()).then_some(&first.event.store_link),
                "events": events,
            });
        }
        let place = self.choices.selected.and_then(|id| self.shown.place_of(id));
        place.map_or(Value::Null, |place| {
            let tournaments: Vec<Value> = place
                .iter()
                .map(|view| self.told_tournament(view, cx))
                .collect();
            json!({"kind": "tournament", "title": place[0].city(), "tournaments": tournaments})
        })
    }
}

impl Inspect for MapTab {
    fn inspect(&self, _: &Window, cx: &App) -> Value {
        let camera = self.camera();
        let pins: Vec<Value> = self.laid_pins().iter().map(told_pin).collect();
        let home = self.home().map(|home| {
            let label = self.services.settings.current().home.label.clone();
            json!({"at": [home.latitude, home.longitude], "tooltip": t_with("map.home", &[("place", &label)])})
        });
        let size = self.stage.size;
        let in_view = self.tiles_in_view(cx);
        let drawn = in_view
            .iter()
            .filter(|tile| self.tiles.drawn(&tile.key).is_some())
            .count();
        let shade = match crate::camera::shade(cx) {
            Shade::Dark => "dark",
            Shade::Light => "light",
        };
        json!({
            "loaded": self.loader.loaded(),
            "status": self.status_text(),
            "picking": self.choices.picking,
            "tiles_note": self.tiles.down(),
            "tiles": {
                "pending": self.tiles.pending(), "failed": self.tiles.failures(), "shade": shade,
                "in_view": in_view.len(), "drawn": drawn,
            },
            "camera": [camera.centre.latitude, camera.centre.longitude, camera.zoom],
            "moved": self.choices.camera.is_some(),
            "size": [size.width, size.height],
            "pins": pins,
            "home": home,
            "panel": self.told_panel(cx),
            "stores": self.choices.stores,
            "types": self.choices.types.selected(),
            "regions": self.choices.regions.selected(),
            "credits": self.credits_open,
        })
    }
}
