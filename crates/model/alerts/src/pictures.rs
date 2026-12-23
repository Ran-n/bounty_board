/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.608953
+ Revised: 	2026/12/15 20:24:15.608953
*/

//! Use case: give alerts about a tournament page a picture, its best prize (`prizes::cover`), so a channel that
//! shows pictures (Telegram) has one for them as it has for products. Alerts that already have one, or aren't
//! about a page or a tournament, are left as they are.

use crate::alert::Alert;
use crate::dispatch::PictureFinder;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use bounty_board_events::ports::{Events, Prizes};
use bounty_board_events::prizes::cover;
use std::collections::BTreeMap;

/// Finds the prize picture of the tournament page an alert is about.
pub struct AlertPictures<F> {
    uow: F,
}

impl<F> AlertPictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Prizes + Events,
{
    pub fn new(uow: F) -> Self {
        Self { uow }
    }
}

impl<F> PictureFinder for AlertPictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Prizes + Events,
{
    fn add(&self, alerts: Vec<Alert>) -> Result<Vec<Alert>, StoreError> {
        let unwanted =
            |a: &Alert| !a.image.is_empty() || (a.page_url.is_none() && a.regional_id.is_none());
        if alerts.iter().all(unwanted) {
            return Ok(alerts);
        }
        let mut work = self.uow.begin()?;
        let tables = work.prizes().all()?;
        let galleries = work.prizes().pictures()?;
        let pages: BTreeMap<i64, String> = work
            .events()
            .regionals()?
            .into_iter()
            .map(|t| (t.id, t.regional.page_url))
            .collect();
        let covers: BTreeMap<&String, String> = galleries
            .iter()
            .map(|(url, gallery)| {
                let table = tables.get(url).map_or(&[][..], Vec::as_slice);
                (url, cover(table, gallery))
            })
            .collect();
        let pictured = alerts
            .into_iter()
            .map(|alert| {
                if !alert.image.is_empty() {
                    return alert;
                }
                let page = page_of(&alert, &pages).unwrap_or_default();
                let image = covers.get(&page).cloned().unwrap_or_default();
                Alert { image, ..alert }
            })
            .collect();
        Ok(pictured)
    }
}

/// The tournament page the alert is about, if any.
fn page_of(alert: &Alert, pages: &BTreeMap<i64, String>) -> Option<String> {
    alert
        .page_url
        .clone()
        .filter(|url| !url.is_empty())
        .or_else(|| alert.regional_id.and_then(|id| pages.get(&id).cloned()))
}
