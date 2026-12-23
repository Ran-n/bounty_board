/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.264487
+ Revised: 	2026/12/21 02:55:58.792337
*/

//! How the tab looks: the chips over the map, a line of what is on it, then the map with the panel of the venue picked
//! beside it.

mod panel;
mod pins;
mod stage;
mod store_panel;

#[cfg(test)]
pub(crate) use pins::fill_of;
#[cfg(feature = "test-driver")]
pub(crate) use pins::{fill_name, pin_name};

use crate::{MapTab, actions::Chips};
use bounty_board_i18n::{label, t};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{Button, Chip, ChipFilter},
    style::{SMALL, note, row},
    theme::{self, Role},
};
use gpui::{Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};

/// The room between the rows.
const GAP: f32 = 8.0;
/// The side panel's width.
pub(crate) const PANEL_WIDTH: f32 = 360.0;

impl MapTab {
    fn chips(&self, cx: &Context<Self>) -> [Div; 3] {
        let stores = Chip::new("map-stores", t("map.store_events"))
            .picked(self.choices.stores)
            .on_click(cx.listener(|tab, _, _, cx| tab.toggle_stores(cx)));
        let types = ChipFilter::new("map-type", &self.choices.types, str::to_owned)
            .on_toggle(cx.listener(|tab, key: &str, _, cx| tab.toggle(Chips::Types, key, cx)));
        let regions = ChipFilter::new("map-region", &self.choices.regions, |region| {
            label("region", region)
        })
        .on_toggle(cx.listener(|tab, key: &str, _, cx| tab.toggle(Chips::Regions, key, cx)));
        [
            row().gap(px(6.0)).child(stores),
            div().child(types),
            div().child(regions),
        ]
    }

    /// What is on the map, or that a click sets home; the note of tiles that fail; Cancel while picking.
    pub(crate) fn status_text(&self) -> String {
        if self.choices.picking {
            t("map.picking")
        } else if self.loader.loaded() {
            self.shown.status()
        } else {
            t("common.loading")
        }
    }

    fn status_line(&self, cx: &Context<Self>) -> Div {
        let palette = theme::active(cx);
        let color = if self.choices.picking {
            palette.ink(Role::Info)
        } else {
            palette.fg_dim
        };
        let status = note(self.status_text(), cx)
            .text_color(color)
            .located("map-status");
        let tiles = self
            .tiles
            .down()
            .then(|| note(t("map.tiles_unavailable"), cx).located("map-tiles-note"));
        let cancel = self.choices.picking.then(|| {
            Button::new("map-cancel-pick", t("common.cancel"))
                .quiet()
                .icon(Icon::Close)
                .on_click(cx.listener(|tab, _, _, cx| tab.stop_picking(cx)))
        });
        row()
            .flex_wrap()
            .gap(px(GAP))
            .min_h(px(SMALL * 1.4))
            .child(status)
            .children(tiles)
            .children(cancel)
    }
}

impl Render for MapTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [stores, types, regions] = self.chips(cx);
        let map = if self.loader.loaded() {
            self.tiles_after_frame(window, cx);
            self.stage(window, cx)
        } else {
            div().flex_1().into_any_element()
        };
        let panel = self.panel(window, cx);
        let below = div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(12.0))
            .child(map)
            .children(panel);
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(GAP))
            .child(stores)
            .child(types)
            .child(regions)
            .child(self.status_line(cx))
            .child(below)
    }
}
