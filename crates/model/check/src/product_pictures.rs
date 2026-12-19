/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.376276
+ Revised: 	2026/12/19 22:51:07.376276
*/

//! Use case: keep a local copy of product pictures (see `SavedPictures`): the list's picture of every product, and
//! every picture on the product pages read this session. Pictures of a page just opened are saved straight away
//! ([`ProductPictures::save`]), so they show from the copy the next time.

use crate::products::ProductWatch;
use bounty_board_alerts::Notifications;
use bounty_board_core::pictures::{ImageSource, PictureFiles, SavedPictures, WantedPictures};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_products::Products;
use std::sync::Arc;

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

    /// Downloads every wanted picture without a copy yet; how many were saved (a background lookup).
    pub fn fill_missing(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        self.saved.fill_missing(self, stop)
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
