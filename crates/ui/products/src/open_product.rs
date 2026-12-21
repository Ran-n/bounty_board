/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:23.594932
+ Revised: 	2026/12/20 14:59:23.594932
*/

//! The product whose page is open, and going round its pictures.

use crate::ProductsTab;
use bounty_board_check::product_card::{pictures_of, turned};
use bounty_board_core::enlarged::Turn;
use bounty_board_settings::view_state::ProductFilters;
use bounty_board_ui_shared::tab::{Tab, Taken};
use gpui::{Context, Point};

/// How the picture shown big is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Zoom {
    #[default]
    Small,
    /// Enlarged in place. Not remembered between runs.
    Enlarged,
}

/// Which product's page is open, and the picture shown big on it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct OpenProduct {
    id: Option<i64>,
    /// Its address; empty, or of no picture of the product: the first one.
    picked: String,
    zoom: Zoom,
}

impl OpenProduct {
    pub(crate) fn new(id: Option<i64>, picked: &str) -> Self {
        Self {
            id,
            picked: picked.to_owned(),
            zoom: Zoom::Small,
        }
    }

    pub(crate) fn id(&self) -> Option<i64> {
        self.id
    }

    pub(crate) fn picked(&self) -> &str {
        &self.picked
    }

    pub(crate) fn zoom(&self) -> Zoom {
        self.zoom
    }

    /// Another product, or none: from its first picture. The same one keeps the picture picked.
    fn turn_to(&mut self, id: Option<i64>) {
        if id != self.id {
            self.picked.clear();
        }
        self.id = id;
        self.zoom = Zoom::Small;
    }

    pub(crate) fn save_into(&self, saved: &mut ProductFilters) {
        saved.open_product = self.id;
        saved.picked_picture = match self.id {
            Some(_) => self.picked.clone(),
            None => String::new(), // on the list there is nothing to remember
        };
    }
}

impl ProductsTab {
    /// Show a product's page; `None`: back to the list, where it was left. It opens even when that can't be saved.
    pub(crate) fn open_product(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        self.open.turn_to(id);
        if let Some(link) = self.opened().map(|view| view.product.link.clone()) {
            self.pages.try_again(&link);
        }
        self.page_scroll.set_offset(Point::default());
        let _told = self.save(cx);
        self.read_page(cx);
        self.refresh(cx); // the page's change history is read for it
    }

    /// Show the picture at `url` big.
    pub(crate) fn pick(&mut self, url: String, cx: &mut Context<Self>) {
        self.open.picked = url;
        let _told = self.save(cx);
        cx.notify();
    }

    /// The open product's pictures; none on the list.
    pub(crate) fn pictures(&self) -> Vec<String> {
        self.opened().map_or_else(Vec::new, |view| {
            pictures_of(view, self.pages.details(&view.product.link))
        })
    }

    /// Show the open product's next or previous picture, going round; taken when there was another to show.
    pub(crate) fn step(&mut self, turn: Turn, cx: &mut Context<Self>) -> Taken {
        let Some(url) = turned(&self.pictures(), &self.open.picked, turn) else {
            return Taken::No;
        };
        self.pick(url, cx);
        Taken::Yes
    }

    /// Enlarge the picture shown big in place, or make it small again.
    pub(crate) fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        if self.opened().is_none() {
            return; // a click on a page that has been closed since
        }
        self.open.zoom = zoom;
        cx.notify();
    }
}
