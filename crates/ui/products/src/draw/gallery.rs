/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:24.120022
+ Revised: 	2026/12/20 16:31:48.069002
*/

//! The open product's pictures: one big, with ‹ and › over it and "2 / 5" and a thumbnail of each under it when there are
//! several. A click on the big one enlarges it in place.

use super::tiles::{no_picture, picture_label};
use crate::{ProductsTab, open_product::Zoom};
use bounty_board_check::{
    ProductView,
    product_card::{picked_at, picture_counter},
};
use bounty_board_core::enlarged::Turn;
use bounty_board_i18n::{shared, t};
use bounty_board_ui_shared::{
    Located,
    controls::Tile,
    pictures::{Picture, Stage, picture_arrow},
    style::{ROUND, column, note, row},
    theme,
};
use gpui::{App, Context, Div, ParentElement, Styled, Window, div, px};

/// Pictures and details stand side by side from this width of the window on.
const SIDE_BY_SIDE: f32 = 768.0;
const BIG_PICTURE_HEIGHT: f32 = 420.0;
const THUMB: f32 = 64.0;

/// Whether the pictures take the page's whole width, the details under them.
pub(super) fn gallery_is_wide(zoom: Zoom, window: &Window) -> bool {
    zoom == Zoom::Enlarged || f32::from(window.viewport_size().width) < SIDE_BY_SIDE
}

/// The pictures gone round, which of them is shown big, and what they show in words.
struct Set {
    urls: Vec<String>,
    at: usize,
    label: String,
}

impl ProductsTab {
    pub(super) fn gallery(&self, view: &ProductView, cx: &Context<Self>) -> Div {
        let urls = self.pictures();
        let gallery = column().min_w_0().gap(px(10.0));
        if urls.is_empty() {
            let mark = no_picture("product-no-picture".to_owned(), 64.0, cx);
            return gallery.child(frame(cx).child(mark));
        }
        let set = Set {
            at: picked_at(&urls, self.open.picked()),
            label: picture_label(view),
            urls,
        };
        let several = set.urls.len() > 1;
        let gallery = match self.open.zoom() {
            Zoom::Enlarged => gallery.child(self.enlarged(&set, cx)),
            Zoom::Small => {
                let counter = picture_counter(set.at, set.urls.len(), shared());
                let counter = counter.map(|words| note(words, cx).located("product-counter"));
                gallery
                    .child(self.big(&set, cx))
                    .children(counter.map(|counter| div().child(counter)))
            }
        };
        gallery.children(several.then(|| self.thumbnails(&set, cx)))
    }

    /// The picture shown big, and the arrows to the others.
    fn big(&self, set: &Set, cx: &Context<Self>) -> Div {
        let source = self.image(&set.urls[set.at]);
        let picture = Picture::new("product-picture-image", &source, set.label.clone());
        let content = frame(cx).child(picture.labelled_outside());
        let big = Tile::new("product-picture", content)
            .plain()
            .tooltip(format!("{}\n{}", set.label, t("prizes.view_bigger")))
            .on_click(cx.listener(|tab, _, _, cx| tab.set_zoom(Zoom::Enlarged, cx)));
        let big = div().relative().child(big);
        if set.urls.len() < 2 {
            return big;
        }
        let arrow = |id: &'static str, turn: Turn| {
            let step = cx.listener(move |tab, (): &(), _, cx| {
                tab.step(turn, cx);
            });
            let act = move |window: &mut Window, cx: &mut App| step(&(), window, cx);
            picture_arrow(id, turn, px(BIG_PICTURE_HEIGHT), act)
        };
        big.child(arrow("product-previous", Turn::Previous))
            .child(arrow("product-next", Turn::Next))
    }

    fn enlarged(&self, set: &Set, cx: &Context<Self>) -> Stage {
        let close = cx.listener(|tab, (): &(), _, cx| tab.set_zoom(Zoom::Small, cx));
        let step = cx.listener(|tab, turn: &Turn, _, cx| {
            tab.step(*turn, cx);
        });
        Stage::new(
            ("product-stage", set.label.clone()),
            (&set.urls, set.at),
            |url| self.image(url),
            &self.services.browsers,
        )
        .on_close(move |window, cx| close(&(), window, cx))
        .on_step(move |turn, window, cx| step(&turn, window, cx))
    }

    /// A thumbnail of each picture; a click shows it big.
    fn thumbnails(&self, set: &Set, cx: &Context<Self>) -> Div {
        let thumbnail = |(at, url): (usize, &String)| {
            let id = format!("product-thumb-{at}");
            let picture = Picture::new(format!("{id}-image"), &self.image(url), set.label.clone());
            let content = div().size(px(THUMB)).p(px(4.0));
            let url = url.clone();
            Tile::new(id, content.child(picture.labelled_outside()))
                .selected(at == set.at)
                .tooltip(t("products.show_picture"))
                .on_click(cx.listener(move |tab, _, _, cx| tab.pick(url.clone(), cx)))
        };
        let thumbnails = set.urls.iter().enumerate().map(thumbnail);
        row().flex_wrap().gap(px(6.0)).children(thumbnails)
    }
}

/// The place of the picture shown big.
fn frame(cx: &App) -> Div {
    div()
        .h(px(BIG_PICTURE_HEIGHT))
        .p(px(10.0))
        .rounded(px(ROUND))
        .bg(theme::active(cx).surface_high)
}
