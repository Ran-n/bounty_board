/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:20.209036
+ Revised: 	2026/12/23 18:00:02.621095
*/

//! The map itself: the tiles in the theme's shade, home, the pins over it, the camera buttons in its top right corner
//! and the tiles' credits behind the ⓘ in its bottom right one.

use crate::{
    MapTab,
    stage::{follow, measured},
    tiles::RIM,
};
use bounty_board_i18n::t;
use bounty_board_map::{ESRI_ATTRIBUTION, ESRI_TERMS, OSM_COPYRIGHT, PlacedTile, TileLayer};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{IconButton, Link, ring},
    style::{ROUND_CARD, SMALL, column},
    theme,
};
use gpui::{
    AnyElement, BoxShadow, Context, Div, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Styled, Window, canvas, div, hsla, img, point, px,
};

/// How far the buttons and the credits keep from the map's edges.
const INSET: f32 = 12.0;

impl MapTab {
    pub(crate) fn stage(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = theme::active(cx);
        let tiles = self.tiles_in_view(cx);
        let tiles: Vec<AnyElement> = tiles.iter().filter_map(|tile| self.tile(tile)).collect();
        let me = cx.entity();
        let (place, press) = (self.stage.place.clone(), self.press().clone());
        let (measure, held) = (me.clone(), me);
        let watch = canvas(
            move |bounds, window, cx| measured(&measure, &place, bounds, (window, cx)),
            move |_, (), window, _| follow(&held, &press, window),
        );
        let stage = div()
            .id("map-stage")
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded(px(ROUND_CARD))
            .bg(palette.surface)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|tab, event, _, cx| tab.mouse_down(event, cx)),
            )
            .on_scroll_wheel(cx.listener(|tab, event, _, cx| tab.scrolled(event, cx)))
            .child(watch.absolute().size_full())
            .children(tiles)
            .children(self.home_pin(window, cx))
            .children(self.pins(window, cx))
            .child(self.camera_buttons(cx))
            .child(self.credits(cx))
            .located("map-stage");
        self.with_keys(stage, window, cx)
    }

    /// `stage` with the keyboard: a stop of Tab with the ring, unless a pin has that.
    fn with_keys(
        &self,
        stage: impl IntoElement,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        // The ring lies outside the map, which cuts what leaves it.
        let own_ring = self
            .ringed()
            .is_none()
            .then(|| ring(&self.keyboard, ROUND_CARD, window, cx));
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .track_focus(&self.keyboard)
            .tab_index(0)
            .on_key_down(cx.listener(|tab, event, window, cx| tab.key(event, window, cx)))
            .child(stage)
            .children(own_ring.flatten())
            .into_any_element()
    }

    /// A tile where it lies, when it is there; whole pixels each way, so no seam shows between two.
    fn tile(&self, placed: &PlacedTile) -> Option<AnyElement> {
        let drawn = self.tiles.drawn(&placed.key)?;
        let (left, top) = (placed.left.floor(), placed.top.floor());
        // A base tile reaches a pixel further each way, so neighbours overlap and no gap shows where the map sits at a
        // fraction of a pixel; the place names, see-through, would show such an overlap twice.
        let overlap = match placed.key.layer {
            TileLayer::Base(_) => 1.0,
            TileLayer::Reference(_) => 0.0,
        };
        let (right, bottom) = (
            (placed.left + placed.size).ceil() + overlap,
            (placed.top + placed.size).ceil() + overlap,
        );
        // The picture's rim (see `tiles::decoded`) falls just outside the box, which hides it.
        let rim = placed.size / 256.0 * f64::from(RIM);
        let (inset_left, inset_top) = (placed.left - left - rim, placed.top - top - rim);
        let picture = img(drawn.clone())
            .absolute()
            .left(px(inset_left as f32))
            .top(px(inset_top as f32))
            .size(px((placed.size + 2.0 * rim) as f32));
        let tile = div()
            .absolute()
            .left(px(left as f32))
            .top(px(top as f32))
            .w(px((right - left) as f32))
            .h(px((bottom - top) as f32))
            .overflow_hidden()
            .child(picture);
        Some(tile.into_any_element())
    }

    /// Zoom in, zoom out and "Show every pin", in a box of their own.
    fn camera_buttons(&self, cx: &Context<Self>) -> impl IntoElement {
        let palette = theme::active(cx);
        let zoom_in = IconButton::new("map-zoom-in", Icon::Add, t("map.zoom_in"))
            .on_click(cx.listener(|tab, _, _, cx| tab.zoom_by(1.0, cx)));
        let zoom_out = IconButton::new("map-zoom-out", Icon::Remove, t("map.zoom_out"))
            .on_click(cx.listener(|tab, _, _, cx| tab.zoom_by(-1.0, cx)));
        let show_all = IconButton::new("map-show-all", Icon::FitScreen, t("map.show_all"))
            .on_click(cx.listener(|tab, _, _, cx| tab.fit_all(cx)));
        column()
            .absolute()
            .top(px(INSET))
            .right(px(INSET))
            .p(px(2.0))
            .rounded(px(10.0))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.outline)
            .shadow(shadow(8.0, 0.3))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(zoom_in)
            .child(zoom_out)
            .child(show_all)
            .located("map-camera-buttons")
    }

    /// The tiles' credits, as their licences ask: behind the ⓘ, each a link to its terms.
    fn credits(&self, cx: &Context<Self>) -> Div {
        let palette = theme::active(cx);
        let button = IconButton::new("map-credits", Icon::InfoOutline, t("map.credits"))
            .over_picture()
            .on_click(cx.listener(|tab, _, _, cx| tab.toggle_credits(cx)));
        let open = self.credits_open.then(|| {
            let esri = Link::new("map-credits-esri", ESRI_ATTRIBUTION)
                .on_click(cx.listener(|tab, _, _, cx| tab.open(ESRI_TERMS, cx)));
            let osm = Link::new("map-credits-osm", t("map.osm_contributors"))
                .on_click(cx.listener(|tab, _, _, cx| tab.open(OSM_COPYRIGHT, cx)));
            column()
                .gap(px(4.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(palette.surface)
                .border_1()
                .border_color(palette.outline)
                .text_size(px(SMALL))
                .text_color(palette.fg)
                .child(esri)
                .child(osm)
                .located("map-credits-list")
        });
        column()
            .absolute()
            .bottom(px(INSET))
            .right(px(INSET))
            .items_end()
            .gap(px(6.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(open)
            .child(button)
    }
}

/// A soft black shadow `blur` wide, `opacity` dark.
pub(crate) fn shadow(blur: f32, opacity: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: hsla(0.0, 0.0, 0.0, opacity),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
    }]
}
