/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:06.404954
+ Revised: 	2026/12/20 14:46:01.697336
*/

//! Read side for the window: tournaments and event pages enriched with what the window shows (parsed dates,
//! registration opening, coordinates, distance from home, entry price, prizes), store events near home, plus the
//! notification log and check history. Each tournament carries its venue's country and the players going to it.

mod views;

pub use views::{RegionalView, StoreEventView};

use bounty_board_alerts::{NotificationRecord, Notifications};
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::dates::parse_date_range;
use bounty_board_core::events::{FieldChange, TOURNAMENT_TYPES, tournament_type};
use bounty_board_core::geo::distance_km;
use bounty_board_core::store::{RunRecord, Runs, StoreError, UnitOfWorkFactory};
use bounty_board_core::tracking::{TrackedPage, TrackedRegional};
use bounty_board_events::calendar::{CalendarEntry, CalendarError, build_calendar};
use bounty_board_events::phone_countries::country_in_address;
use bounty_board_events::registration::parse_registration_opening;
use bounty_board_events::{Events, Prizes};
use bounty_board_i18n::Translator;
use bounty_board_players::Attendance;
use bounty_board_products::Prices;
use bounty_board_settings::{KNOWN_REGIONS, SettingsRepository, home_of};
use bounty_board_stores::{StoreEvents, Venues, distance_from};
use jiff::Timestamp;
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use views::Enrichment;

/// How many alerts the Alerts tab shows: the latest ones.
pub const LATEST_ALERTS: usize = 200;

/// A change and when it was detected.
pub type DatedChange = (Timestamp, FieldChange);

/// What the window reads.
pub struct Board<F> {
    uow: F,
    settings: Arc<dyn SettingsRepository>,
    clock: Arc<dyn Clock>,
}

/// A unit of work with everything the board reads.
pub trait BoardWork:
    Events + Prizes + Venues + Attendance + Prices + StoreEvents + Notifications + Runs
{
}

impl<W> BoardWork for W where
    W: Events + Prizes + Venues + Attendance + Prices + StoreEvents + Notifications + Runs
{
}

impl<F> Board<F>
where
    F: UnitOfWorkFactory,
    F::Work: BoardWork,
{
    pub fn new(uow: F, settings: Arc<dyn SettingsRepository>, clock: Arc<dyn Clock>) -> Self {
        Self {
            uow,
            settings,
            clock,
        }
    }

    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    pub fn today(&self) -> Date {
        local_date(self.clock.now())
    }

    /// Every tournament, as the window shows it.
    pub fn regionals(&self) -> Result<Vec<RegionalView>, StoreError> {
        let origin = home_of(&self.settings.current());
        let today = self.today();
        let mut work = self.uow.begin()?;
        let tracked = work.events().regionals()?;
        let found = Enrichment {
            located: work.venues().known()?,
            countries: work.venues().countries()?,
            going: work.attendance().all()?,
            prices: work.prices().all()?,
            prizes: work.prizes().all()?,
            pictures: work.prizes().pictures()?,
            pages: work
                .events()
                .pages()?
                .into_iter()
                .map(|p| (p.page.url.clone(), p))
                .collect(),
        };
        drop(work);
        Ok(tracked
            .into_iter()
            .map(|t| regional_view(t, &found, origin, today))
            .collect())
    }

    /// Stored store events within `radius_km` of home (`None` or 0: the listed radius,
    /// `Settings::store_radius_km`; all of them when home isn't set), by start time.
    pub fn store_events(&self, radius_km: Option<i64>) -> Result<Vec<StoreEventView>, StoreError> {
        let settings = self.settings.current();
        let origin = home_of(&settings);
        let radius = radius_km
            .filter(|r| *r != 0)
            .unwrap_or_else(|| settings.store_radius_km());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a radius in km is far below 2^52"
        )]
        let radius = radius as f64;
        let tracked = self.uow.begin()?.store_events().tracked()?;
        let favourites = &settings.stores.favourite_stores;
        Ok(tracked
            .into_iter()
            .filter_map(|t| {
                let km = distance_from(origin, &t.event);
                if km.is_some_and(|km| km > radius) {
                    return None;
                }
                Some(StoreEventView {
                    favourite: favourites.contains(&t.event.store_id),
                    distance_km: km,
                    first_seen: t.first_seen,
                    removed_at: t.removed_at,
                    last_changed_at: t.last_changed_at,
                    event: t.event,
                })
            })
            .collect())
    }

    pub fn store_event_changes(&self, event_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        self.uow.begin()?.store_events().changes(event_id)
    }

    pub fn store_names(&self) -> Result<BTreeMap<i64, String>, StoreError> {
        self.uow.begin()?.store_events().store_names()
    }

    pub fn pages(&self) -> Result<Vec<TrackedPage>, StoreError> {
        self.uow.begin()?.events().pages()
    }

    /// The regions of `views`: known ones in display order, then any others alphabetically.
    pub fn regions(&self, views: &[RegionalView]) -> Vec<String> {
        let seen = views
            .iter()
            .map(|v| v.regional.region.as_str())
            .filter(|r| !r.is_empty());
        known_first(seen, &KNOWN_REGIONS)
    }

    /// The tournament types of `views`: known ones in display order, then any others alphabetically.
    pub fn tournament_types(&self, views: &[RegionalView]) -> Vec<String> {
        known_first(
            views.iter().map(|v| v.tournament.as_str()),
            &TOURNAMENT_TYPES,
        )
    }

    /// The tournament's own changes and its page's (prizes, title…), newest first.
    pub fn changes(&self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        let mut work = self.uow.begin()?;
        let mut all = work.events().changes(regional_id)?;
        let page_url = work
            .events()
            .regionals()?
            .into_iter()
            .find(|t| t.id == regional_id)
            .map(|t| t.regional.page_url);
        if let Some(url) = page_url.filter(|url| !url.is_empty()) {
            all.extend(work.events().page_changes(&url)?);
        }
        all.sort_by_key(|change| std::cmp::Reverse(change.0));
        Ok(all)
    }

    /// The latest [`LATEST_ALERTS`] alerts, newest first.
    pub fn notifications(&self) -> Result<Vec<NotificationRecord>, StoreError> {
        self.latest_notifications(LATEST_ALERTS)
    }

    /// The latest `limit` alerts, newest first.
    pub fn latest_notifications(
        &self,
        limit: usize,
    ) -> Result<Vec<NotificationRecord>, StoreError> {
        self.uow.begin()?.notifications().recent(limit)
    }

    pub fn unread_count(&self) -> Result<i64, StoreError> {
        self.uow.begin()?.notifications().unread_count()
    }

    /// Marks every alert read; how many were unread.
    pub fn mark_all_read(&self) -> Result<i64, StoreError> {
        let mut work = self.uow.begin()?;
        let marked = work.notifications().mark_all_read(self.clock.now())?;
        bounty_board_core::store::UnitOfWork::commit(work)?;
        Ok(marked)
    }

    pub fn last_run(&self) -> Result<Option<RunRecord>, StoreError> {
        self.uow.begin()?.runs().last()
    }

    /// The dated tournaments of `views` as a calendar file.
    pub fn calendar(&self, views: &[RegionalView]) -> Result<String, CalendarError> {
        self.calendar_in(bounty_board_i18n::shared(), views)
    }

    /// [`Board::calendar`] with descriptions in `translator`'s language.
    pub fn calendar_in(
        &self,
        translator: &Translator,
        views: &[RegionalView],
    ) -> Result<String, CalendarError> {
        let entries: Vec<CalendarEntry> = views
            .iter()
            .filter_map(|v| {
                let span = v.span?;
                let r = &v.regional;
                let values = [
                    ("organizer", &r.organizer as &dyn std::fmt::Display),
                    ("link", &r.link),
                ];
                Some(CalendarEntry {
                    uid: format!("regional-{}@bounty_board", v.id),
                    start: span.start,
                    end: span.end,
                    summary: format!("{} - {}", v.tournament, v.city()),
                    location: r.venue.clone(),
                    description: translator.t("calendar.description", &values),
                    url: r.link.clone(),
                })
            })
            .collect();
        build_calendar(&entries, self.clock.now())
    }
}

/// `seen` with the `known` ones first in their order, then the others alphabetically, each once.
pub(crate) fn known_first<'a>(seen: impl Iterator<Item = &'a str>, known: &[&str]) -> Vec<String> {
    let seen: BTreeSet<&str> = seen.collect();
    let mut ordered: Vec<String> = known
        .iter()
        .filter(|k| seen.contains(**k))
        .map(|k| (*k).to_owned())
        .collect();
    ordered.extend(
        seen.iter()
            .filter(|s| !known.contains(s))
            .map(|s| (*s).to_owned()),
    );
    ordered
}

fn regional_view(
    t: TrackedRegional,
    found: &Enrichment,
    origin: Option<bounty_board_core::geo::Coordinates>,
    today: Date,
) -> RegionalView {
    let r = &t.regional;
    let span = parse_date_range(&r.date_text);
    let opens = (!r.registration_note.is_empty())
        .then(|| parse_registration_opening(&r.registration_note, span.map(|s| s.start), today))
        .flatten();
    let place = found.located.get(&r.venue).copied().flatten();
    let on_page = found.pages.get(&r.page_url);
    let country = found
        .countries
        .get(&r.venue)
        .cloned()
        .flatten()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| {
            country_in_address(&r.venue).map_or_else(String::new, |c| c.code.to_owned())
        });
    RegionalView {
        id: t.id,
        span,
        first_seen: t.first_seen,
        removed_at: t.removed_at,
        last_changed_at: t
            .last_changed_at
            .max(on_page.and_then(|p| p.last_changed_at)),
        registration_opens_at: opens,
        coordinates: place,
        distance_km: origin.zip(place).map(|(a, b)| distance_km(a, b)),
        price: found.prices.get(&t.id).cloned(),
        prizes: found.prizes.get(&r.page_url).cloned().unwrap_or_default(),
        prize_pictures: found.pictures.get(&r.page_url).cloned().unwrap_or_default(),
        tournament: tournament_type(on_page.map_or("", |p| p.page.title.as_str())).to_owned(),
        country,
        going: found.going.get(&t.id).cloned().unwrap_or_default(),
        regional: t.regional,
    }
}
