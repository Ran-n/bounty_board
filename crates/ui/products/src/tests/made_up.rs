/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:03:23.885107
+ Revised: 	2026/12/20 15:32:16.476844
*/

//! A made-up model of the products: what is stored, and a site whose pages answer when the test says so.

use super::demo::{four, moved};
use crate::{ProductsData, Services, services::DatedChange};
use bounty_board_check::ProductView;
use bounty_board_core::{
    failures::{Source, SourceError, failure_text},
    pictures::ImageSource,
    store::StoreError,
    testing::{FakeClock, start},
};
use bounty_board_products::ProductDetails;
use bounty_board_settings::{
    Browsers,
    testing::{FakeBrowserCatalog, FakeSettings},
};
use jiff::Timestamp;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
};

/// What the site answers for a product's own page.
#[derive(Clone)]
pub enum Page {
    Says(ProductDetails),
    Fails(SourceError),
    /// The reader has a bug.
    Panics,
}

pub struct Model {
    pub listing: Result<Vec<ProductView>, StoreError>,
    pub last_read: Option<Timestamp>,
    pub changes: BTreeMap<i64, Vec<DatedChange>>,
    /// By link; any other says nothing.
    pub pages: BTreeMap<String, Page>,
    /// The pages read so far, and how often the site was asked for one.
    pub known: BTreeMap<String, ProductDetails>,
    pub pages_read: Vec<String>,
    /// The pictures with a copy.
    pub saved: BTreeSet<String>,
    pub checking: bool,
    /// How often a check was asked for.
    pub checks: usize,
    pub problem: Option<SourceError>,
    /// Product pages are not answered until it is off.
    pub held: bool,
}

/// What the tab reads; what may wait, asked for on the thread the window runs on, fails the test.
pub struct FakeProducts {
    model: Mutex<Model>,
    let_go: Condvar,
    folder: PathBuf,
    window: thread::ThreadId,
}

impl FakeProducts {
    pub fn with<T>(&self, change: impl FnOnce(&mut Model) -> T) -> T {
        change(&mut self.model())
    }

    pub fn let_go(&self) {
        self.with(|model| model.held = false);
        self.let_go.notify_all();
    }

    /// The page of the product at `link` was read already this session.
    pub fn knows(&self, link: &str, details: ProductDetails) {
        self.with(|model| model.known.insert(link.to_owned(), details));
    }

    /// Where the copy of the picture at `url` is.
    pub fn copy_of(&self, url: &str) -> PathBuf {
        let name = url.rsplit('/').next().unwrap_or_default();
        self.folder.join(name.replace(".webp", ".png"))
    }

    fn model(&self) -> MutexGuard<'_, Model> {
        let model = self.model.lock();
        model.unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The same, for what reads the disk or the network.
    fn away(&self) -> MutexGuard<'_, Model> {
        let here = thread::current().id();
        assert_ne!(here, self.window, "read on the UI thread");
        self.model()
    }
}

impl ProductsData for FakeProducts {
    fn listing(&self) -> Result<Vec<ProductView>, StoreError> {
        self.away().listing.clone()
    }

    fn last_read(&self) -> Result<Option<Timestamp>, StoreError> {
        Ok(self.away().last_read)
    }

    fn changes(&self, product_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        let changes = self.away().changes.get(&product_id).cloned();
        Ok(changes.unwrap_or_default())
    }

    fn details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        let mut model = self.away();
        if let Some(known) = model.known.get(link) {
            return Ok(known.clone());
        }
        model.pages_read.push(link.to_owned());
        let held = self.let_go.wait_while(model, |model| model.held);
        let mut model = held.unwrap_or_else(std::sync::PoisonError::into_inner);
        let page = model.pages.get(link).cloned();
        let details = match page {
            Some(Page::Says(details)) => details,
            Some(Page::Fails(error)) => return Err(error),
            Some(Page::Panics) => panic!("KeyError: facts"),
            None => ProductDetails::default(),
        };
        model.known.insert(link.to_owned(), details.clone());
        Ok(details)
    }

    fn known_details(&self, link: &str) -> Option<ProductDetails> {
        self.away().known.get(link).cloned()
    }

    fn image(&self, url: &str) -> ImageSource {
        if self.away().saved.contains(url) {
            ImageSource::File(self.copy_of(url))
        } else {
            ImageSource::Url(url.to_owned())
        }
    }

    fn save_pictures(&self, urls: Vec<String>) -> usize {
        let mut model = self.away();
        let before = model.saved.len();
        model.saved.extend(urls);
        model.saved.len() - before
    }

    fn check_now(&self) {
        let mut model = self.model();
        model.checks += 1;
        model.checking = true;
    }

    fn checking(&self) -> bool {
        self.model().checking
    }

    fn problem(&self) -> String {
        let model = self.model();
        let problem = model.problem.as_ref();
        problem.map_or_else(String::new, |error| {
            failure_text(error, Source::OfficialSite)
        })
    }
}

pub struct World {
    pub data: Arc<FakeProducts>,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
}

impl World {
    /// The products, read just now; their pictures' copies are in `folder`, once they have one.
    pub fn new(products: Vec<ProductView>, folder: PathBuf) -> Self {
        let model = Model {
            last_read: (!products.is_empty()).then(start),
            listing: Ok(products),
            changes: BTreeMap::new(),
            pages: BTreeMap::new(),
            known: BTreeMap::new(),
            pages_read: Vec::new(),
            saved: BTreeSet::new(),
            checking: false,
            checks: 0,
            problem: None,
            held: false,
        };
        Self {
            data: Arc::new(FakeProducts {
                model: Mutex::new(model),
                let_go: Condvar::new(),
                folder,
                window: thread::current().id(),
            }),
            settings: Arc::default(),
            clock: FakeClock::default(),
        }
    }

    /// The four products of the ported tests, the booster's release date moved.
    pub fn listed() -> Self {
        let world = Self::new(four(), PathBuf::from("C:/pictures"));
        world.data.with(|model| {
            model.changes.insert(1, vec![moved()]);
        });
        world
    }

    pub fn services(&self) -> Services {
        let installed = FakeBrowserCatalog::new(Vec::new());
        let browsers = Browsers::new(Arc::new(installed), self.settings.clone());
        Services {
            data: self.data.clone(),
            settings: self.settings.clone(),
            browsers: Arc::new(browsers),
            clock: Arc::new(self.clock.clone()),
        }
    }
}
