/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:55.663870
+ Revised: 	2026/12/21 15:42:44.999798
*/

//! Use case: entry prices for Regionals.
//!
//! After each check, every upcoming Regional's ticket page is read and the most likely entry price kept. A few
//! pages are read at once ([`PAGES_AT_ONCE`]), each price stored as soon as its page is in. Prices only come from
//! ticket pages; the user can't set one.

use crate::ports::{Prices, TicketPage, TicketPageError, TicketPages};
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::dates::parse_date_range;
use bounty_board_core::fan_out::{Failure, Outcomes, Plan, fan_out};
use bounty_board_core::money::TicketPrice;
use bounty_board_core::pricing::find_ticket_price;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::tracking::TrackedRegional;
use bounty_board_events::ports::Events;
use jiff::civil::Date;
use std::sync::Arc;

const TARGET: &str = "bounty_board::ticket_prices";

/// Ticket pages are on several sellers' sites, some behind bot walls (Tixr's DataDome): a few at once, not a
/// burst. Pages read in the hidden page window still go one at a time (the window reads one page at a time).
pub const PAGES_AT_ONCE: usize = 4;

/// The entry prices of the upcoming Regionals.
pub struct TicketPrices<F> {
    uow: F,
    pages: Arc<dyn TicketPages>,
    clock: Arc<dyn Clock>,
}

/// How many pages were tried, and how many read.
#[derive(Default)]
struct Count {
    tried: usize,
    read: usize,
}

impl<F> TicketPrices<F>
where
    F: UnitOfWorkFactory,
    F::Work: Events + Prices,
{
    pub fn new(uow: F, pages: Arc<dyn TicketPages>, clock: Arc<dyn Clock>) -> Self {
        Self { uow, pages, clock }
    }

    /// What the ticket pages are read with.
    pub fn pages(&self) -> &Arc<dyn TicketPages> {
        &self.pages
    }

    /// Reads the ticket page of every upcoming Regional until `stop` is set; returns how many were read. A page
    /// that can't be read (logged by the adapter) is tried again at the next check.
    pub fn refresh(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        let due = self.due()?;
        let total = due.len();
        let plan = Plan::new(PAGES_AT_ONCE, "ticket-page").stopped_by(stop);
        let read = |t: &TrackedRegional| self.pages.read(&t.regional.link);
        let count = fan_out(due, read, &plan, |outcomes| self.store_each(outcomes))?;
        if count.tried < total {
            // the fan-out ends early only when stopped
            tracing::info!(target: TARGET, "ticket price lookups interrupted after {}", count.read);
        }
        if count.read > 0 {
            tracing::info!(target: TARGET, "read {} ticket page(s)", count.read);
        }
        Ok(count.read)
    }

    fn store_each(
        &self,
        outcomes: &mut Outcomes<'_, TrackedRegional, TicketPage, TicketPageError>,
    ) -> Result<Count, StoreError> {
        let mut count = Count::default();
        for outcome in outcomes {
            count.tried += 1;
            match outcome.result {
                Ok(page) => self.store(&outcome.item, &page)?,
                Err(Failure::Error(_)) => continue, // logged by the adapter; the next check tries again
                Err(Failure::Bug(text)) => panic!("{text}"),
            }
            count.read += 1;
        }
        Ok(count)
    }

    fn store(&self, tracked: &TrackedRegional, page: &TicketPage) -> Result<(), StoreError> {
        let money = find_ticket_price(&page.text, &page.currency);
        let shown = money
            .as_ref()
            .map_or_else(|| "not shown".to_owned(), |m| m.label());
        let price = TicketPrice {
            money,
            checked_at: self.clock.now(),
        };
        let mut work = self.uow.begin()?;
        work.prices().put(tracked.id, &price)?;
        work.commit()?;
        tracing::debug!(target: TARGET, "ticket price for regional {}: {shown}", tracked.id);
        Ok(())
    }

    fn due(&self) -> Result<Vec<TrackedRegional>, StoreError> {
        let today = local_date(self.clock.now());
        let mut work = self.uow.begin()?;
        let tracked = work.events().regionals()?;
        work.commit()?;
        Ok(tracked.into_iter().filter(|t| upcoming(t, today)).collect())
    }
}

fn upcoming(tracked: &TrackedRegional, today: Date) -> bool {
    if tracked.removed_at.is_some() || tracked.regional.link.is_empty() {
        return false;
    }
    parse_date_range(&tracked.regional.date_text).is_none_or(|span| span.end >= today)
}
