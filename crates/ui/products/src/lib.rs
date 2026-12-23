/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:18.737685
+ Revised: 	2026/12/20 15:32:16.202985
*/

//! The Products tab: the official product list as tiles of one size, in one of two orders, and each product's own page.
//!
//! A click on a tile opens the product's page in the tab; its details and other pictures are read from the site the
//! first time (`page_reads`), and its pictures are saved then. The filters, the order, the open product and the picture
//! shown big are remembered between runs. What is listed, in which order and in which words is `bounty_board_check`'s
//! (`product_list`, `product_card`); here it is read ([`services`]), drawn (`draw`) and kept.

mod draw;
#[cfg(feature = "test-driver")]
mod inspect;
mod listing;
mod open_product;
mod page_reads;
pub mod services;
#[cfg(test)]
mod tests;

pub use services::{FromModel, ProductsData, Services};

use bounty_board_check::{ProductList, ProductView};
use bounty_board_core::{enlarged::Turn, pictures::ImageSource};
use bounty_board_settings::{Settings, ViewState, view_state::ProductFilters};
use bounty_board_ui_shared::{
    Loader,
    fields::TextInput,
    settings::{Saved, save},
    tab::{Request, Tab, Taken},
};
use gpui::{AppContext, Context, Entity, EventEmitter, Keystroke, ScrollHandle, Window};
use jiff::Timestamp;
use listing::{Grid, Scroll};
use open_product::OpenProduct;
use page_reads::PageReads;
use services::{DatedChange, Images, Snapshot};
use std::sync::Arc;

pub struct ProductsTab {
    services: Services,
    list: ProductList,
    search: Entity<TextInput>,
    /// As last read.
    products: Vec<ProductView>,
    /// Whether the list is being read now.
    under_way: bool,
    /// When it was last read; `Some(None)`: never. `None` until this tab's own data was read.
    last_read: Option<Option<Timestamp>>,
    /// The changes of the product they were read for: a page shows none until its own are read.
    history: Option<(i64, Vec<DatedChange>)>,
    /// As at the last look: the saved copies of the pictures that had one.
    images: Images,
    grid: Grid,
    open: OpenProduct,
    pages: PageReads,
    page_scroll: ScrollHandle,
    loader: Loader<Self, Option<i64>, Snapshot>,
}

impl ProductsTab {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = services.settings.current().view.products.clone();
        let list = ProductList::new(&saved);
        let search = cx.new(|cx| TextInput::new("products-search", &list.query, window, cx));
        cx.subscribe(&search, Self::hear_search).detach();
        cx.observe_window_bounds(window, |tab, window, cx| {
            tab.fit(f32::from(window.viewport_size().width), cx);
        })
        .detach();
        let data = Arc::clone(&services.data);
        let load = move |open| Snapshot::read(&*data, open);
        Self {
            list,
            search,
            products: Vec::new(),
            under_way: false,
            last_read: None,
            history: None,
            images: Images::new(),
            grid: Grid::for_width(f32::from(window.viewport_size().width)),
            open: OpenProduct::new(saved.open_product, &saved.picked_picture),
            pages: PageReads::default(),
            page_scroll: ScrollHandle::new(),
            loader: Loader::new("the products", load, Self::show),
            services,
        }
    }

    /// Read the product list now, without the rest of a check.
    fn check_now(&mut self, cx: &mut Context<Self>) {
        self.services.data.check_now();
        self.look_at_the_check();
        cx.notify();
    }

    fn look_at_the_check(&mut self) {
        self.under_way = self.services.data.checking();
    }

    fn show(&mut self, read: Snapshot, cx: &mut Context<Self>) {
        self.look_at_the_check();
        self.last_read = Some(read.last_read);
        self.list.offer_categories_of(&read.listing);
        self.products = read.listing;
        self.history = read.history;
        self.images.extend(read.images);
        if let Some((link, details)) = read.page {
            self.pages.known(link, details);
        }
        if !self.products.is_empty() && self.opened().is_none() {
            self.open = OpenProduct::default(); // no longer listed: back to the list
        }
        self.arrange(Scroll::Stay);
        self.read_page(cx);
        cx.notify();
    }

    /// The product whose page is open, when it is listed.
    fn opened(&self) -> Option<&ProductView> {
        let id = self.open.id()?;
        self.products.iter().find(|view| view.id == id)
    }

    /// Put what this tab remembers in `saved`.
    fn remember_in(&self, saved: &mut ProductFilters) {
        self.list.save_into(saved);
        self.open.save_into(saved);
    }

    fn save(&self, cx: &mut Context<Self>) -> Saved {
        let settings = &self.services.settings;
        let now = settings.current();
        let mut filters = now.view.products.clone();
        self.remember_in(&mut filters);
        if now.view.products == filters {
            return Saved::Yes;
        }
        let change = |settings: &mut Settings| settings.view.products.clone_from(&filters);
        save(&**settings, change, cx)
    }

    /// What to draw for the picture at `url`.
    fn image(&self, url: &str) -> ImageSource {
        let known = self.images.get(url).cloned();
        known.unwrap_or_else(|| ImageSource::Url(url.to_owned()))
    }
}

impl EventEmitter<Request> for ProductsTab {}

impl Tab for ProductsTab {
    /// Reads the products again; the list keeps what it shows until they arrive.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.look_at_the_check();
        self.loader.request(self.open.id(), cx);
        cx.notify();
    }

    fn save_into(&self, view: &mut ViewState) {
        self.remember_in(&mut view.products);
    }

    /// Left and Right go round the open product's pictures, the enlarged one too. With Ctrl, Alt, Shift or the Windows
    /// key held they are left alone, so no shortcut is lost.
    fn on_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> Taken {
        let held = key.modifiers;
        if held.control || held.alt || held.shift || held.platform {
            return Taken::No;
        }
        match key.key.as_str() {
            "left" => self.step(Turn::Previous, cx),
            "right" => self.step(Turn::Next, cx),
            _ => Taken::No,
        }
    }
}
