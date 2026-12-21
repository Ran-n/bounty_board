/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:23.707621
+ Revised: 	2026/12/20 14:59:23.707621
*/

//! Reading a product's own page from the site: once, when it is opened, on a thread of its own, and then saving its
//! pictures, so that they show from the copies the next time.

use crate::{
    ProductsTab,
    services::{Images, images_of},
};
use bounty_board_core::failures::{Source, SourceError, failure_text};
use bounty_board_products::ProductDetails;
use bounty_board_ui_shared::{
    background::{Job, JobError, run},
    tab::Tab,
};
use gpui::Context;
use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    sync::Arc,
};

const DETAILS_THREAD: &str = "bounty-board-product-page";
const PICTURES_THREAD: &str = "bounty-board-product-pictures";

/// The product pages, by link: those read, those being read, and why the others couldn't be.
#[derive(Default)]
pub(crate) struct PageReads {
    read: HashMap<String, ProductDetails>,
    under_way: HashSet<String>,
    /// Tried again when the product is opened again.
    failed: HashMap<String, JobError<SourceError>>,
}

impl PageReads {
    pub(crate) fn details(&self, link: &str) -> Option<&ProductDetails> {
        self.read.get(link)
    }

    /// Why the page couldn't be read, in words.
    pub(crate) fn problem(&self, link: &str) -> Option<String> {
        let failed = self.failed.get(link)?;
        Some(failed.text(|error| failure_text(error, Source::OfficialSite)))
    }

    /// The page was read already.
    pub(crate) fn known(&mut self, link: String, details: ProductDetails) {
        self.failed.remove(&link);
        self.read.insert(link, details);
    }

    pub(crate) fn try_again(&mut self, link: &str) {
        self.failed.remove(link);
    }

    fn is_wanted(&self, link: &str) -> bool {
        !(self.read.contains_key(link)
            || self.under_way.contains(link)
            || self.failed.contains_key(link))
    }
}

/// What reading a product's page gives: what it says, and where its pictures are drawn from.
pub(crate) type PageRead = Result<(ProductDetails, Images), JobError<SourceError>>;

impl ProductsTab {
    /// Read the open product's page, unless it was read, is being read or could not be.
    pub(crate) fn read_page(&mut self, cx: &mut Context<Self>) {
        let opened = self.opened();
        let Some((id, link)) = opened.map(|view| (view.id, view.product.link.clone())) else {
            return;
        };
        if !self.pages.is_wanted(&link) {
            return;
        }
        self.pages.under_way.insert(link.clone());
        let (data, page) = (Arc::clone(&self.services.data), link.clone());
        run(
            Job::new(DETAILS_THREAD).label(format!("product page {link}")),
            cx,
            move || {
                let details = data.details(&page)?;
                let images = images_of(&*data, &details.pictures);
                Ok((details, images))
            },
            move |tab, result, cx| tab.page_read((id, link), result, cx),
        );
    }

    /// Show the page read, or why it could not be; then save its pictures.
    pub(crate) fn page_read(
        &mut self,
        (id, link): (i64, String),
        result: PageRead,
        cx: &mut Context<Self>,
    ) {
        self.pages.under_way.remove(&link);
        match result {
            Ok((details, images)) => {
                self.images.extend(images);
                self.save_pictures(&link, details.pictures.clone(), cx);
                self.pages.known(link, details);
            }
            Err(error) => {
                self.pages.failed.insert(link, error);
            }
        }
        if self.open.id() == Some(id) {
            cx.notify();
        }
    }

    /// On a thread of their own: they show from the site until then, and from the copies once these are read again.
    fn save_pictures(&self, link: &str, pictures: Vec<String>, cx: &mut Context<Self>) {
        if pictures.is_empty() {
            return;
        }
        let data = Arc::clone(&self.services.data);
        let what = format!("saving the pictures of product page {link}");
        run(
            Job::new(PICTURES_THREAD).label(what),
            cx,
            move || Ok::<_, Infallible>(data.save_pictures(pictures)),
            |tab, saved, cx| {
                if saved.is_ok_and(|count| count > 0) {
                    tab.refresh(cx);
                }
            },
        );
    }
}
