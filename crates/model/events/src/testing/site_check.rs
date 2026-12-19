/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 16:18:08.873589
+ Revised: 	2026/12/15 16:30:22.534183
*/

//! What a check of the official site stores, without its alerts: the store side of `model/check`'s site check,
//! in the order Python's `CheckSite._update` writes it. Tests seed their stores with it the way Python's tests ran
//! `wired.check.run()` over the fake site, so the tournaments, prize tables and galleries they read are the ones
//! a check would have stored, and a tournament the site stops listing is marked removed by the same diff.

use super::{HasEvents, HasPrizes, MemoryUow};
use crate::ports::{EventSource, Events, Prizes, RegionalsPage};
use bounty_board_core::diff::{diff_pages, diff_regionals};
use bounty_board_core::events::EventPage;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use jiff::Timestamp;

const TARGET: &str = "bounty_board::check_site";

/// Reads the site through `source` and stores what it lists at `now`. A tournament page that can't be read, or
/// lists no tournaments, is skipped as the check skips it (the first with a warning); the events list unreadable is
/// [`StoreError::Failed`], as nothing could be stored.
pub fn store_site<S>(
    uow: &MemoryUow<S>,
    source: &dyn EventSource,
    now: Timestamp,
) -> Result<(), StoreError>
where
    S: HasEvents + HasPrizes + Clone + Send,
{
    let pages = source
        .fetch_event_pages()
        .map_err(|error| StoreError::Failed(format!("the events list: {error}")))?;
    store_pages(uow, &pages, now)?;
    for url in source.tournament_pages(&pages) {
        match source.fetch_regionals(&url) {
            Ok(listing) => store_listing(uow, &url, &listing, now)?,
            Err(error) => {
                tracing::warn!(target: TARGET, "tournament page {url} unreadable: {error}")
            }
        }
    }
    Ok(())
}

fn store_pages<S>(uow: &MemoryUow<S>, pages: &[EventPage], now: Timestamp) -> Result<(), StoreError>
where
    S: HasEvents + Clone + Send,
{
    let mut work = uow.begin()?;
    let stored: Vec<_> = work.events().stored_pages()?.into_values().collect();
    work.events()
        .apply_page_diff(&diff_pages(&stored, pages), now)?;
    work.commit()
}

fn store_listing<S>(
    uow: &MemoryUow<S>,
    url: &str,
    listing: &RegionalsPage,
    now: Timestamp,
) -> Result<(), StoreError>
where
    S: HasEvents + HasPrizes + Clone + Send,
{
    if listing.regionals.is_empty() {
        return Ok(());
    }
    let mut work = uow.begin()?;
    let stored = work.events().stored_regionals(url)?;
    let diff = diff_regionals(&stored, &listing.regionals);
    work.events().apply_regional_diff(&diff, now)?;
    if !listing.prizes.is_empty() {
        work.prizes().replace(url, &listing.prizes)?;
        work.prizes().replace_pictures(url, &listing.pictures)?;
    }
    work.commit()
}
