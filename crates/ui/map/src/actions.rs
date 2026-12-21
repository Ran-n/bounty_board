/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.092939
+ Revised: 	2026/12/21 02:55:58.637217
*/

//! What the tab's controls do: the chips, a pin, the panel's buttons, picking home and the credits. Each changes the
//! choices, lays the map out again from what was read (a selection or a chip needs no new read) and saves what is
//! remembered.

use crate::{MapTab, TARGET};
use bounty_board_core::{geo::Coordinates, option_filter::Toggle};
use bounty_board_i18n::t;
use bounty_board_map::{ClusterTap, Entry, Ident, Pin, Tap, cluster_tap};
use bounty_board_ui_shared::{
    favourites::toggle_favourite_store,
    links, messages,
    settings::{Saved, refusal_text},
};
use gpui::{Context, Pixels, Point};

/// Which chip row a toggle is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chips {
    Types,
    Regions,
}

impl MapTab {
    /// A chip changed: only the pins change, and the camera stays where it is.
    pub(crate) fn toggle(&mut self, chips: Chips, key: &str, cx: &mut Context<Self>) {
        let filter = match chips {
            Chips::Types => &mut self.choices.types,
            Chips::Regions => &mut self.choices.regions,
        };
        filter.toggle(Toggle::of(key));
        self.filters_changed(cx);
    }

    /// The store events chip.
    pub(crate) fn toggle_stores(&mut self, cx: &mut Context<Self>) {
        self.choices.stores = !self.choices.stores;
        self.filters_changed(cx);
    }

    fn filters_changed(&mut self, cx: &mut Context<Self>) {
        self.choices.filters_changed();
        self.lay_out(cx);
        let _ = self.save(cx); // a refusal is told as a message
    }

    /// Opens the panel of `venue`, or closes the one open.
    pub(crate) fn select(&mut self, venue: Option<Ident>, cx: &mut Context<Self>) {
        self.choices.select(venue);
        self.lay_out(cx);
        let _ = self.save(cx); // a refusal is told as a message
    }

    /// A click on `pin`: a lone venue opens its panel; venues sharing it are zoomed in on, or listed.
    pub(crate) fn tap(&mut self, pin: &Pin, cx: &mut Context<Self>) {
        match pin.tap() {
            Tap::Open(venue) => self.select(Some(venue), cx),
            Tap::Cluster => self.open_cluster(&pin.members, cx),
        }
    }

    /// Zooms in until a shared pin's venues fill the map; where zooming can't pull them apart, lists them in the panel.
    pub(crate) fn open_cluster(&mut self, members: &[Entry], cx: &mut Context<Self>) {
        if members.is_empty() {
            return;
        }
        match cluster_tap(members, self.camera().zoom, self.stage.size) {
            ClusterTap::Zoom(camera) => self.move_to(camera, cx),
            ClusterTap::Choose(venues) => {
                self.choices.chooser = Some(venues);
                let _ = self.save(cx); // a refusal is told as a message
                cx.notify();
            }
        }
    }

    /// Closes a shared pin's list.
    pub(crate) fn close_chooser(&mut self, cx: &mut Context<Self>) {
        self.choices.chooser = None;
        self.lay_out(cx);
        let _ = self.save(cx); // a refusal is told as a message
    }

    /// Cancel, or a home picked: clicks on the map do nothing again.
    pub(crate) fn stop_picking(&mut self, cx: &mut Context<Self>) {
        self.choices.picking = false;
        tracing::info!(target: TARGET, "home pick on the map ended");
        cx.notify();
    }

    /// A click on the map, not on a pin, at `at` in the window: while picking, home is set there.
    pub(crate) fn map_clicked(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.credits_open = false;
        if self.choices.picking {
            let place = self
                .camera()
                .place_at(self.stage.size, self.stage.local(at));
            self.set_home(place, cx);
        }
        cx.notify();
    }

    /// Saves `place` as home and ends picking, whether it worked or not; the store events around it are searched.
    pub(crate) fn set_home(&mut self, place: Coordinates, cx: &mut Context<Self>) {
        let saved = self.services.data.set_home_at(place);
        self.stop_picking(cx);
        match saved {
            Ok(()) => {
                if self.services.settings.current().stores.enabled {
                    self.services.data.search_stores(); // around the new home, now
                }
                messages::show(t("map.home_set"), cx);
            }
            Err(refused) => {
                tracing::error!(target: TARGET, "setting home from the map failed: {refused}");
                messages::error(refusal_text(refused), cx);
            }
        }
        self.lay_out(cx);
    }

    /// The store's favourite button.
    pub(crate) fn toggle_favourite(&mut self, store_id: i64, cx: &mut Context<Self>) {
        let data = std::sync::Arc::clone(&self.services.data);
        if toggle_favourite_store(store_id, |id| data.toggle_favourite(id), cx) == Saved::Yes {
            self.request(cx);
        }
    }

    /// Register: the tournament's registration page, and the saved players' strip to copy from.
    pub(crate) fn register(&mut self, regional_id: i64, link: &str, cx: &mut Context<Self>) {
        links::open(&self.services.browsers, link, cx);
        self.panels
            .update(cx, |panels, cx| panels.show_players(regional_id, cx));
    }

    /// Opens `url` in the chosen browser.
    pub(crate) fn open(&self, url: &str, cx: &mut Context<Self>) {
        links::open(&self.services.browsers, url, cx);
    }

    /// The ⓘ in the corner: the tiles' credits unfold, or fold again.
    pub(crate) fn toggle_credits(&mut self, cx: &mut Context<Self>) {
        self.credits_open = !self.credits_open;
        cx.notify();
    }
}
