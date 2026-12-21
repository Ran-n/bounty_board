/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:23.340216
+ Revised: 	2026/12/20 14:59:23.340216
*/

//! What the tab needs of the model.

use bounty_board_alerts::Notifications;
use bounty_board_check::{
    ProductPictures, ProductView, ProductWatch, Scheduler, scheduler::SchedulerWork,
};
use bounty_board_core::{
    clock::Clock,
    events::FieldChange,
    failures::SourceError,
    pictures::ImageSource,
    store::{StoreError, UnitOfWorkFactory},
};
use bounty_board_products::ProductDetails;
use bounty_board_settings::{Browsers, SettingsRepository};
use jiff::Timestamp;
use std::{collections::HashMap, sync::Arc};

/// A change and when it was seen.
pub type DatedChange = (Timestamp, FieldChange);

/// What the tab reads and asks for. Called from background jobs, except the last three, which wait for nothing.
pub trait ProductsData: Send + Sync {
    fn listing(&self) -> Result<Vec<ProductView>, StoreError>;

    /// When the list was last read from the site (`None` before the first time).
    fn last_read(&self) -> Result<Option<Timestamp>, StoreError>;

    /// A product's changes, the newest first.
    fn changes(&self, product_id: i64) -> Result<Vec<DatedChange>, StoreError>;

    /// What the product's own page says, read from the site once per session.
    fn details(&self, link: &str) -> Result<ProductDetails, SourceError>;

    /// The same when it was read already, without reading it.
    fn known_details(&self, link: &str) -> Option<ProductDetails>;

    /// What to draw for a picture's address: its saved copy when there is one.
    fn image(&self, url: &str) -> ImageSource;

    /// Downloads the pictures without a copy yet; how many were saved.
    fn save_pictures(&self, urls: Vec<String>) -> usize;

    /// Asks for the product list to be read now, on its own; [`Self::checking`] from then on.
    fn check_now(&self);

    /// Whether the product list is being read, on its own or in a full check.
    fn checking(&self) -> bool;

    /// Why the latest read of the list failed, in words; empty once one succeeded.
    fn problem(&self) -> String;
}

/// The same, on the model.
pub struct FromModel<F> {
    pub watch: Arc<ProductWatch<F>>,
    pub pictures: Arc<ProductPictures<F>>,
    pub scheduler: Arc<Scheduler<F>>,
}

impl<F> ProductsData for FromModel<F>
where
    F: UnitOfWorkFactory + 'static,
    F::Work: SchedulerWork + Notifications,
{
    fn listing(&self) -> Result<Vec<ProductView>, StoreError> {
        self.watch.listing()
    }

    fn last_read(&self) -> Result<Option<Timestamp>, StoreError> {
        self.watch.last_read()
    }

    fn changes(&self, product_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        self.watch.changes(product_id)
    }

    fn details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        self.watch.details(link)
    }

    fn known_details(&self, link: &str) -> Option<ProductDetails> {
        self.watch.known_details(link)
    }

    fn image(&self, url: &str) -> ImageSource {
        self.pictures.image(url)
    }

    fn save_pictures(&self, urls: Vec<String>) -> usize {
        self.pictures.save(urls, None)
    }

    fn check_now(&self) {
        self.scheduler.trigger_products_check();
    }

    fn checking(&self) -> bool {
        self.scheduler.checking() || self.scheduler.checking_products()
    }

    fn problem(&self) -> String {
        self.watch.problem()
    }
}

#[derive(Clone)]
pub struct Services {
    pub data: Arc<dyn ProductsData>,
    pub settings: Arc<dyn SettingsRepository>,
    pub browsers: Arc<Browsers>,
    pub clock: Arc<dyn Clock>,
}

/// What each picture's address is drawn from.
pub(crate) type Images = HashMap<String, ImageSource>;

/// Where `urls` are to be drawn from now.
pub(crate) fn images_of<'a>(
    data: &dyn ProductsData,
    urls: impl IntoIterator<Item = &'a String>,
) -> Images {
    let urls = urls.into_iter().filter(|url| !url.is_empty());
    urls.map(|url| (url.clone(), data.image(url))).collect()
}

/// What the tab shows, as one read found it.
pub(crate) struct Snapshot {
    pub(crate) listing: Vec<ProductView>,
    pub(crate) last_read: Option<Timestamp>,
    /// The changes of the product open when it was asked for.
    pub(crate) history: Option<(i64, Vec<DatedChange>)>,
    /// That product's page, by its link, when it was read already.
    pub(crate) page: Option<(String, ProductDetails)>,
    pub(crate) images: Images,
}

impl Snapshot {
    /// Reads everything, `open` being the product whose page is open.
    pub(crate) fn read(data: &dyn ProductsData, open: Option<i64>) -> Result<Self, StoreError> {
        let history = open.map(|id| data.changes(id).map(|changes| (id, changes)));
        let history = history.transpose()?;
        let listing = data.listing()?;
        let opened = listing.iter().find(|view| Some(view.id) == open);
        let page = opened.and_then(|view| {
            let link = &view.product.link;
            Some((link.clone(), data.known_details(link)?))
        });
        let own = page.iter().flat_map(|(_, details)| &details.pictures);
        let listed = listing.iter().map(|view| &view.product.image);
        Ok(Self {
            images: images_of(data, listed.chain(own)),
            last_read: data.last_read()?,
            listing,
            history,
            page,
        })
    }
}
