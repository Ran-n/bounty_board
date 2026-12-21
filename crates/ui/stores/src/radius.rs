/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:30.803906
+ Revised: 	2026/12/21 02:15:30.803906
*/

//! The radius the tab lists: a slider over its stops, the km it is on and a button back to the radius in Settings
//! (the Python app's `ui/views/radius_filter.py`). Dragging lists the events at each stop it passes; letting go saves the
//! pick and searches TCG+ again when it reaches past the area searched last.

use crate::StoresTab;
use bounty_board_check::store_list::{RadiusSlider, StoreWords, searches_again};
use bounty_board_settings::Settings;
use bounty_board_ui_shared::{
    Icon,
    controls::{IconButton, Slider},
    icons::icon,
    settings::{Saved, save},
    style::row,
    theme,
};
use gpui::{Context, Div, ParentElement, Styled, div, px};
use std::sync::Arc;

/// How wide the slider is.
const SLIDER_WIDTH: f32 = 200.0;
/// Fits the longest label, "A menos de 500 km" (es, gl), so it never wraps or shifts the slider.
pub(crate) const LABEL_WIDTH: f32 = 124.0;
/// The label's letters.
pub(crate) const LABEL_SIZE: f32 = 13.0;

/// The stop a slider's value is on.
fn stop(value: f64) -> usize {
    value.round().max(0.0) as usize
}

impl StoresTab {
    /// The slider passed a stop: the list follows. Stops passed while one is read are merged into the next read.
    pub(crate) fn radius_moved(&mut self, at: usize, cx: &mut Context<Self>) {
        if at != self.slider.at() {
            self.slider.move_to(at);
            self.request(cx);
            cx.notify();
        }
    }

    /// Let go: the pick is saved (none on the radius in Settings).
    pub(crate) fn radius_picked(&mut self, at: usize, cx: &mut Context<Self>) {
        self.slider.move_to(at);
        let pick = self.slider.pick(&self.services.cards.settings.current());
        self.save_radius(pick, cx);
    }

    /// Back to the radius in Settings.
    pub(crate) fn radius_reset(&mut self, cx: &mut Context<Self>) {
        self.save_radius(None, cx);
    }

    /// Remember `km` as the tab's radius, then search TCG+ again if it reaches past the area searched. A refusal puts
    /// the slider back.
    fn save_radius(&mut self, km: Option<i64>, cx: &mut Context<Self>) {
        let settings = Arc::clone(&self.services.cards.settings);
        let change = |settings: &mut Settings| settings.view.stores.radius_km = km;
        let saved = save(&*settings, change, cx);
        if saved == Saved::No || km.is_none() {
            self.slider = RadiusSlider::new(&settings.current());
        }
        let data = &self.services.data;
        if searches_again(&settings.current(), |km| data.covers(km)) {
            data.search_again();
        }
        self.searching = data.searching();
        self.request(cx);
        cx.notify();
    }

    /// The slider, what it is on and the button back to the radius in Settings.
    pub(crate) fn radius(&self, words: &StoreWords<'_>, cx: &Context<Self>) -> Div {
        let (slider, settings) = (&self.slider, self.services.cards.settings.current());
        let last = slider.steps().len().saturating_sub(1) as f64;
        let moves = Slider::new("stores-radius", slider.at() as f64, 0.0..=last)
            .on_change(cx.listener(|tab, value: &f64, _, cx| tab.radius_moved(stop(*value), cx)))
            .on_release(cx.listener(|tab, value: &f64, _, cx| tab.radius_picked(stop(*value), cx)));
        let label = div()
            .flex_none()
            .w(px(LABEL_WIDTH))
            .text_size(px(LABEL_SIZE))
            .whitespace_nowrap()
            .child(words.radius(slider.km()));
        let default = settings.stores.radius_km;
        let reset = IconButton::new(
            "stores-radius-reset",
            Icon::RestartAlt,
            words.radius_reset(default),
        )
        .enabled(!slider.is_on_settings(&settings))
        .on_click(cx.listener(|tab, _, _, cx| tab.radius_reset(cx)));
        let dim = theme::active(cx).fg_dim;
        row()
            .flex_none()
            .gap(px(2.0))
            .child(icon(Icon::NearMeOutlined, 18.0, dim))
            .child(label)
            .child(div().flex_none().w(px(SLIDER_WIDTH)).child(moves))
            .child(reset)
    }
}
