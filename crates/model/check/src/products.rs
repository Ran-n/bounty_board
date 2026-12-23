/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.278092
+ Revised: 	2026/12/23 15:00:13.888957
*/

//! Use case: keep the official product list up to date, alert about new products and changed release dates or
//! prices, and serve the list to the window.
//!
//! The first read stores the whole list quietly: every product already out would otherwise arrive as an alert,
//! and none of them would be news. After that, a product seen for the first time alerts and shows as NEW only
//! when it is an announcement (`is_announcement`): the paged list skips a few products on any one read, so an
//! old product turning up late is stored quietly instead.
//!
//! A product's own page (more pictures, contents, notes) is read when the user opens the product, and kept for
//! the session; it is never stored.
//!
//! Release reminders (a set number of days before) and release day alerts are clock-driven ([`ProductWatch::due`]),
//! sent once per release date like the tournament ones. A release day alert is still sent up to
//! `RELEASE_GRACE_DAYS` late when the PC was off that day (not for products first listed after release).

use crate::problem::Problem;
use crate::recency::Recency;
use crate::source_update::{SourceRefresh, SourceUpdate};
use bounty_board_alerts::sent_since_change;
use bounty_board_alerts::{Alert, AlertKind, AlertText, ChangeLog, DueAlerts, Notifications};
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::events::FieldChange;
use bounty_board_core::failures::{Source, SourceError, failure_text_in};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_i18n::Translator;
use bounty_board_products::products::{is_announcement, release_alert_due};
use bounty_board_products::{Product, ProductDetails, ProductSource, Products, TrackedProduct};
use bounty_board_settings::SettingsRepository;
use jiff::Timestamp;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const TARGET: &str = "bounty_board::products";

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A product list read and stored.
struct StoredRead {
    diff: bounty_board_core::diff::Diff<i64, Product>,
    news: Vec<Product>,
    /// The list was read before: this read may raise alerts.
    read_before: bool,
}

/// A product as the Products tab shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductView {
    pub id: i64,
    pub product: Product,
    pub first_seen: Timestamp,
    pub last_changed_at: Option<Timestamp>,
    /// It was news when first seen (so it can be NEW).
    pub announced: bool,
}

impl Recency for ProductView {
    fn first_seen(&self) -> Timestamp {
        self.first_seen
    }

    fn last_changed_at(&self) -> Option<Timestamp> {
        self.last_changed_at
    }

    fn is_new(&self, now: Timestamp) -> bool {
        self.announced && crate::recency::within_recent(self.first_seen, now)
    }
}

/// What the product use case is built from.
pub struct ProductParts {
    pub source: Arc<dyn ProductSource>,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
}

/// The product list: read, stored, alerted about and shown (Python's `Products`).
pub struct ProductWatch<F> {
    uow: F,
    parts: ProductParts,
    translator: &'static Translator,
    /// What the latest read failed with; none once one succeeds.
    problem: Mutex<Option<SourceError>>,
    /// The product pages read this session, by link, in the order they were read.
    details: Mutex<Vec<(String, ProductDetails)>>,
    /// How many products the latest read of this run listed and stored: 0 before the first, and after one that
    /// failed.
    listed: AtomicUsize,
}

/// The products' log lookups: their last changes and the notification log.
struct ProductLog<'w, W>(&'w mut W);

impl<W: Products + Notifications> ChangeLog for ProductLog<'_, W> {
    fn last_change(&mut self, owner_id: i64, field: &str) -> Result<Option<Timestamp>, StoreError> {
        self.0.products().last_change(owner_id, field)
    }

    fn was_sent(
        &mut self,
        kind: &str,
        owner_id: i64,
        since: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        self.0
            .notifications()
            .sent_for_product(kind, owner_id, since)
    }
}

impl<F> ProductWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: Products + Notifications,
{
    pub fn new(uow: F, parts: ProductParts) -> Self {
        Self {
            uow,
            parts,
            translator: bounty_board_i18n::shared(),
            problem: Mutex::default(),
            details: Mutex::default(),
            listed: AtomicUsize::new(0),
        }
    }

    /// The same use case, writing in `translator`'s language.
    pub fn with_translator(self, translator: &'static Translator) -> Self {
        Self { translator, ..self }
    }

    /// Why the latest read failed, in the words of the language in use now; empty once one succeeded.
    pub fn problem(&self) -> String {
        let problem = locked(&self.problem);
        let worded = problem.as_ref().map(|error| self.worded(error));
        worded.unwrap_or_default()
    }

    fn worded(&self, error: &SourceError) -> String {
        failure_text_in(self.translator, error, Source::OfficialSite)
    }

    /// Reads the list, stores it and says which alerts it raises.
    pub fn read(&self) -> Result<SourceUpdate, StoreError> {
        let now = self.parts.clock.now(); // when the read began, however long it takes
        self.listed.store(0, Ordering::SeqCst);
        let fetched = match self.parts.source.fetch_products() {
            Ok(fetched) => fetched,
            Err(error) => return Ok(self.unreadable(&error)),
        };
        *locked(&self.problem) = None;
        let stored = self.store(&fetched, now)?;
        let listed = stored.diff.added.len() + stored.diff.matched.len();
        self.listed.store(listed, Ordering::SeqCst);
        let found = i64::try_from(listed).unwrap_or(i64::MAX);
        tracing::info!(
            target: TARGET,
            "products: {found} listed ({} first seen, {} of them news; {} changed)",
            stored.diff.added.len(),
            stored.news.len(),
            stored.diff.changed().len()
        );
        if !stored.read_before {
            let added = stored.diff.added.len();
            tracing::info!(target: TARGET, "first read of the product list: {added} stored without alerts");
            return Ok(SourceUpdate {
                found,
                ..SourceUpdate::default()
            });
        }
        Ok(SourceUpdate {
            alerts: self.read_alerts(&stored),
            found,
            problem: None,
        })
    }

    /// Stores the list read; what changed and which new products are news (none on the first read).
    fn store(&self, fetched: &[Product], now: Timestamp) -> Result<StoredRead, StoreError> {
        let mut work = self.uow.begin()?;
        let stored = work.products().stored()?;
        let previous = work.products().last_read()?.map(|at| at.min(now));
        let diff = bounty_board_products::diff_products(&stored, fetched);
        let news: Vec<Product> = match previous {
            None => Vec::new(),
            Some(previous) => diff
                .added
                .iter()
                .filter(|p| is_announcement(p, local_date(previous), local_date(now)))
                .cloned()
                .collect(),
        };
        let keys: Vec<(String, String)> = news
            .iter()
            .map(|p| (p.link.clone(), p.title.clone()))
            .collect();
        work.products().apply_diff(&diff, now, &keys)?;
        work.commit()?;
        Ok(StoredRead {
            diff,
            news,
            read_before: previous.is_some(),
        })
    }

    /// The alerts a stored read raises, as the settings want them.
    fn read_alerts(&self, stored: &StoredRead) -> Vec<Alert> {
        let settings = self.parts.settings.current();
        let text = AlertText::new(self.translator);
        let mut alerts = Vec::new();
        if settings.alerts.new_products {
            alerts.extend(stored.news.iter().map(|p| text.new_product(p)));
        }
        if settings.alerts.changes {
            let changed = stored.diff.changed();
            alerts.extend(
                changed
                    .iter()
                    .map(|m| text.product_changed(&m.value, &m.changes)),
            );
        }
        alerts
    }

    /// The list could not be read: the problem kept, for the tab and the header to word when they show it.
    fn unreadable(&self, error: &SourceError) -> SourceUpdate {
        tracing::warn!(target: TARGET, "product list could not be read: {error}");
        *locked(&self.problem) = Some(error.clone());
        let problem = Problem::new(error.clone(), Source::OfficialSite)
            .within("failure.products")
            .in_words_of(self.translator);
        SourceUpdate::problem(problem)
    }

    /// Release reminders and release day alerts that are due now, each sent once per release date.
    pub fn due_alerts(&self) -> Result<Vec<Alert>, StoreError> {
        let settings = self.parts.settings.current();
        if !settings.alerts.product_releases {
            return Ok(Vec::new());
        }
        let now = self.parts.clock.now();
        let today = local_date(now);
        let text = AlertText::new(self.translator);
        let mut due = Vec::new();
        let mut work = self.uow.begin()?;
        for tracked in work.products().tracked()? {
            let Some((kind, alert)) =
                release_alert(&text, &tracked, today, settings.release_remind_days_before)
            else {
                continue;
            };
            let mut log = ProductLog(&mut work);
            if !sent_since_change(&mut log, kind, (tracked.id, "release_date"), now)? {
                due.push(alert);
            }
        }
        if !due.is_empty() {
            tracing::info!(target: TARGET, "{} product release alert(s) due", due.len());
        }
        Ok(due)
    }

    pub fn listing(&self) -> Result<Vec<ProductView>, StoreError> {
        let tracked = self.uow.begin()?.products().tracked()?;
        Ok(tracked
            .into_iter()
            .map(|p| ProductView {
                id: p.id,
                product: p.product,
                first_seen: p.first_seen,
                last_changed_at: p.last_changed_at,
                announced: p.announced,
            })
            .collect())
    }

    /// What the product's page says beyond the list, read once per session (may block on the network). A page
    /// that can't be read is a `SourceError`, and is read again next time.
    pub fn details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        if let Some(known) = self.known_details(link) {
            return Ok(known);
        }
        let found = self.parts.source.fetch_details(link).inspect_err(|error| {
            tracing::warn!(target: TARGET, "product page {link} could not be read: {error}");
        })?;
        let mut pages = locked(&self.details);
        if !pages.iter().any(|(read, _)| read == link) {
            pages.push((link.to_owned(), found.clone()));
        }
        drop(pages);
        Ok(found)
    }

    /// How many products the latest read of this run listed and stored: 0 before the first read, and while the
    /// latest one failed (the saved pictures are cleared out only after a read that listed some).
    pub fn listed(&self) -> usize {
        self.listed.load(Ordering::SeqCst)
    }

    /// The page's details when already read this session, without reading it.
    pub fn known_details(&self, link: &str) -> Option<ProductDetails> {
        let pages = locked(&self.details);
        let known = pages.iter().find(|(read, _)| read == link);
        known.map(|(_, details)| details.clone())
    }

    /// Every picture on the product pages read this session, in the order the pages were read.
    pub fn page_pictures(&self) -> Vec<String> {
        locked(&self.details)
            .iter()
            .flat_map(|(_, details)| details.pictures.iter().cloned())
            .collect()
    }

    /// When the list was last read successfully (`None` before the first).
    pub fn last_read(&self) -> Result<Option<Timestamp>, StoreError> {
        self.uow.begin()?.products().last_read()
    }

    pub fn changes(&self, product_id: i64) -> Result<Vec<(Timestamp, FieldChange)>, StoreError> {
        self.uow.begin()?.products().changes(product_id)
    }
}

/// The release alert due for `tracked` today, if any: the release day one (or its catch-up), else the reminder.
fn release_alert(
    text: &AlertText<'_>,
    tracked: &TrackedProduct,
    today: jiff::civil::Date,
    remind_days_before: i64,
) -> Option<(AlertKind, Alert)> {
    let product = &tracked.product;
    let release = product.release_date?;
    let days_left = i64::from((release - today).get_days());
    if release_alert_due(release, today, local_date(tracked.first_seen)) {
        let alert = text.product_released(tracked.id, product);
        Some((AlertKind::ProductReleased, alert))
    } else if 0 < days_left && days_left <= remind_days_before {
        let alert = text.product_release_soon(tracked.id, product, days_left);
        Some((AlertKind::ProductReleaseSoon, alert))
    } else {
        None
    }
}

impl<F> SourceRefresh for ProductWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: Products + Notifications,
{
    fn update(&self) -> Result<SourceUpdate, StoreError> {
        self.read()
    }
}

impl<F> DueAlerts for ProductWatch<F>
where
    F: UnitOfWorkFactory,
    F::Work: Products + Notifications,
{
    fn due(&self) -> Result<Vec<Alert>, StoreError> {
        self.due_alerts()
    }
}
