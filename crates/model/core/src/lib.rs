/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.839076
+ Revised: 	2026/12/22 12:14:01.203886
*/

//! The shared base every model crate builds on: dates and periods, places and distances, the tournament types and
//! their change detection, prices, the store event kinds, web links, the clock, the bounded fan-out, the failure
//! kinds every source reports, saved pictures, and the transaction (`UnitOfWork`) the repositories share; and what
//! every part of the window decides alike: its words, its filters, a field's text under edit, a text's selection, the picture enlarged.

pub mod clock;
pub mod dates;
pub mod diff;
pub mod enlarged;
pub mod events;
pub mod failures;
pub mod fan_out;
pub mod geo;
pub mod identity;
pub mod line_edit;
pub mod money;
pub mod option_filter;
pub mod panics;
pub mod period;
pub mod pictures;
pub mod pricing;
pub mod python;
pub mod selection;
pub mod stop;
pub mod store;
pub mod store_event_kinds;
pub mod text;
pub mod tracking;
mod unicode_tables;
pub mod web_links;
pub mod words;

#[cfg(any(test, feature = "test-support"))]
pub mod log_capture;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use clock::{Clock, SystemClock, local_date, utc_now};
pub use dates::{DateRange, parse_date_range};
pub use diff::{
    Diff, Match, StoredPage, StoredRegional, diff_pages, diff_regionals, field_changes,
};
pub use events::{EventPage, FieldChange, Regional, TrackedFields};
pub use failures::{Refusal, SecretVaultError, Source, SourceError, failure_text, os_failure_text};
pub use fan_out::{Failure, Outcome, Plan, fan_out, fan_out_all};
pub use geo::{Coordinates, Place, distance_km};
pub use identity::{
    APP_USER_MODEL_ID, SCRATCH_PC_ENV, SCRATCH_REGISTRY_ROOT, SCRATCH_SERVICE_PREFIX,
    TEST_APP_USER_MODEL_ID,
};
pub use money::{Money, TicketPrice};
pub use period::{Period, parse_period};
pub use pictures::{
    Clearing, ImageSource, PictureError, PictureFiles, PictureReader, Removed, SavedPictures,
    WantedPictures,
};
pub use stop::StopSignal;
pub use store::{
    DataCounts, RunLog, RunOutcome, RunRecord, Runs, Stats, StatsStore, StoreError, UnitOfWork,
    UnitOfWorkFactory,
};
pub use tracking::{TrackedPage, TrackedRegional};
