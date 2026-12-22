/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.376276
+ Revised: 	2026/12/22 12:14:00.959520
*/

//! Use case: keep a local copy of product pictures (see `SavedPictures`): the list's picture of every product, and
//! every picture on the product pages read this session. Pictures of a page just opened are saved straight away
//! ([`ProductPictures::save`]), so they show from the copy the next time.
//!
//! The site gives every product picture a new query string from time to time, and a copy is named by its whole
//! address, so each check would leave one more copy of every picture. After a check that listed products, once the
//! missing pictures are saved, the copies no product of the database and no page read this session shows are
//! deleted (`docs/design-decisions.md`, "Product pictures nothing shows are deleted").

use crate::products::ProductWatch;
use bounty_board_alerts::Notifications;
use bounty_board_core::pictures::{
    Clearing, ImageSource, PictureFiles, SavedPictures, WantedPictures,
};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_products::Products;
use std::sync::Arc;
use std::time::SystemTime;

const TARGET: &str = "bounty_board::pictures";

/// The products' pictures and their local copies.
pub struct ProductPictures<F> {
    uow: F,
    saved: SavedPictures,
    products: Arc<ProductWatch<F>>,
}

impl<F> ProductPictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Products + Notifications,
{
    pub fn new(uow: F, files: Arc<dyn PictureFiles>, products: Arc<ProductWatch<F>>) -> Self {
        Self {
            uow,
            saved: SavedPictures::new(files, "product"),
            products,
        }
    }

    /// Downloads every wanted picture without a copy yet, then deletes the copies nothing shows any more; how many
    /// were saved (a background lookup). Nothing is deleted when the latest read of the list failed or listed
    /// nothing, or once `stop` is set.
    pub fn fill_missing(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        let saved = self.saved.fill_missing(self, stop)?;
        if self.products.listed() == 0 {
            tracing::debug!(target: TARGET, "the product list wasn't read: no picture deleted");
        } else if !stop.is_set() {
            self.clear_out(stop)?;
        }
        Ok(saved)
    }

    /// Deletes the saved copies of the pictures no product and no page read this session shows; how many went.
    fn clear_out(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        let since = SystemTime::now(); // before the kept ones are listed: a page opened meanwhile keeps its copies
        let kept = self.wanted()?;
        Ok(self.saved.clear_out(&Clearing {
            kept: &kept,
            since,
            stop,
        }))
    }

    /// Downloads those of `urls` without a copy, until `stop` is set; how many were saved.
    pub fn save(&self, urls: impl IntoIterator<Item = String>, stop: Option<&StopSignal>) -> usize {
        self.saved.save(urls, stop)
    }

    pub fn has(&self, url: &str) -> bool {
        self.saved.has(url)
    }

    /// The saved copy when there is one, else the URL.
    pub fn image(&self, url: &str) -> ImageSource {
        self.saved.image(url)
    }
}

impl<F> WantedPictures for ProductPictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Products + Notifications,
{
    fn wanted(&self) -> Result<Vec<String>, StoreError> {
        let tracked = self.uow.begin()?.products().tracked()?;
        let mut wanted: Vec<String> = tracked
            .into_iter()
            .map(|t| t.product.image)
            .filter(|image| !image.is_empty())
            .collect();
        wanted.extend(self.products.page_pictures());
        Ok(wanted)
    }
}
