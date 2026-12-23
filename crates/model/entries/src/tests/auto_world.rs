/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.006096
+ Revised: 	2026/12/16 04:26:14.367994
*/

//! The automatic entries' test world (the Python `auto_entry_world.py`): two signed-in players (Alba as Ran's
//! account, Lago as Ana's), store event 5 listed with its registration opening an hour after the start, a clock
//! that moves only when told, a sleep that moves it instead of waiting, and the real dispatcher logging the
//! alerts in the same database (a switch can break it).

use super::world::{Wired, ana_account, ran_account};
use crate::testing::{BreakableSink, EntriesUow};
use crate::{
    AutoEntries, AutoEntryParts, EntryConditions, EntryOutcome, EntryResult, Question,
    QuestionKind, Questionnaire,
};
use bounty_board_alerts::testing::FakeNotifier;
use bounty_board_alerts::{
    AlertKind, DispatchSetup, Dispatcher, NotificationRecord, Notifications,
};
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_core::testing::{EVENTS_URL, start};
use bounty_board_players::{Player, PlayerStore};
use bounty_board_settings::testing::FakeSettings;
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::store_event;
use jiff::{SignedDuration, Timestamp};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(super) const EVENT: i64 = 5;

pub(super) fn opens() -> Timestamp {
    start()
        .checked_add(SignedDuration::from_hours(1))
        .expect("in range")
}

pub(super) fn asks() -> Questionnaire {
    Questionnaire::new(
        vec![Question::new(11, QuestionKind::Text, "Deck name?").required()],
        "",
    )
}

pub(super) fn not_open() -> EntryResult {
    EntryResult::new(EntryOutcome::NotOpen)
}

/// Event 5 as listed: its registration opening at [`opens`].
pub(super) fn listed() -> StoreEvent {
    StoreEvent {
        registration_opens_at: Some(opens()),
        ..store_event(EVENT)
    }
}

pub(super) struct World {
    pub wired: Wired,
    pub auto: Arc<AutoEntries<EntriesUow>>,
    pub sink: Arc<BreakableSink>,
    pub allowed: Arc<AtomicBool>,
    pub slept: Arc<Mutex<Vec<Duration>>>,
}

impl World {
    pub(super) fn new() -> Self {
        Self::with_max_sleep(None)
    }

    /// The world, its timer's thread waiting at most `max_sleep` between passes when given.
    pub(super) fn with_max_sleep(max_sleep: Option<SignedDuration>) -> Self {
        let wired = Wired::new();
        wired.list(&[listed()]);
        name(&wired, wired.ran, "Alba");
        name(&wired, wired.ana, "Lago");
        wired.keep(wired.ran, "token-1", &ran_account());
        wired.keep(wired.ana, "token-2", &ana_account());
        wired.api.with(|s| {
            s.conditions_for
                .insert(EVENT, EntryConditions::opening(opens()))
        });
        let sink = Arc::new(BreakableSink::new(dispatcher(&wired)));
        let allowed = Arc::new(AtomicBool::new(true));
        let slept: Arc<Mutex<Vec<Duration>>> = Arc::default();
        let sleep = recorded_sleep(&slept, &wired.clock);
        let still = Arc::clone(&allowed);
        let parts = World::parts(&wired, &sink);
        let mut auto = AutoEntries::with(
            wired.uow.clone(),
            parts,
            Arc::new(move || still.load(Ordering::SeqCst)),
            Some(sleep),
        )
        .expect("the arms read");
        if let Some(max_sleep) = max_sleep {
            auto.max_sleep = max_sleep;
        }
        Self {
            wired,
            auto: Arc::new(auto),
            sink,
            allowed,
            slept,
        }
    }

    pub(super) fn parts(wired: &Wired, sink: &Arc<BreakableSink>) -> AutoEntryParts<EntriesUow> {
        AutoEntryParts {
            entries: Arc::clone(&wired.entries),
            alerts: Arc::clone(sink) as _,
            clock: Arc::new(wired.clock.clone()),
        }
    }

    pub(super) fn now(&self) -> Timestamp {
        self.wired.clock_now()
    }

    /// Moves the clock to `moment`.
    pub(super) fn at(&self, moment: Timestamp) {
        self.wired.clock.set(moment);
    }

    pub(super) fn posts(&self) -> Vec<String> {
        self.wired.api.posts()
    }

    /// The automatic entry alerts the dispatcher logged, newest first.
    pub(super) fn records(&self) -> Vec<NotificationRecord> {
        let mut work = self.wired.uow.begin().expect("a transaction");
        let recent = work.notifications().recent(50).expect("the log");
        recent
            .into_iter()
            .filter(|r| r.kind == AlertKind::AutoEntry.value())
            .collect()
    }

    pub(super) fn slept(&self) -> Vec<Duration> {
        self.slept.lock().expect("the record").clone()
    }

    pub(super) fn armed_both(&self) {
        assert!(
            self.auto
                .arm(self.wired.ran, EVENT)
                .expect("armed")
                .is_none()
        );
        self.wired.clock.advance(jiff::ToSpan::seconds(1));
        assert!(
            self.auto
                .arm(self.wired.ana, EVENT)
                .expect("armed")
                .is_none()
        );
    }
}

/// The app's dispatcher over the world's database: one channel (the fakes' toast), the fakes' settings.
pub(super) fn dispatcher(wired: &Wired) -> Arc<Dispatcher<EntriesUow>> {
    Arc::new(Dispatcher::new(
        wired.uow.clone(),
        DispatchSetup {
            notifiers: vec![Arc::new(FakeNotifier::new("toast"))],
            settings: Arc::new(FakeSettings::default()),
            clock: Arc::new(wired.clock.clone()),
            fallback_link: EVENTS_URL.to_owned(),
        },
    ))
}

/// A sleep that records each pause and moves `clock` by it instead of waiting.
fn recorded_sleep(
    slept: &Arc<Mutex<Vec<Duration>>>,
    clock: &bounty_board_core::testing::FakeClock,
) -> crate::timer::Sleep {
    let (record, clock) = (Arc::clone(slept), clock.clone());
    Arc::new(move |pause: Duration| {
        record.lock().expect("the record").push(pause);
        clock.advance(jiff::Span::try_from(pause).expect("a span"));
        false
    })
}

fn name(wired: &Wired, player_id: i64, username: &str) {
    wired.uow.update(|state| {
        let mut player: Player = state
            .players
            .all()
            .expect("the players")
            .into_iter()
            .find(|p| p.id == Some(player_id))
            .expect("the player");
        player.username = username.to_owned();
        state.players.save(&player).expect("saved");
    });
}

/// `moment` moved by `by`.
pub(super) fn shift(moment: Timestamp, by: SignedDuration) -> Timestamp {
    moment.checked_add(by).expect("in range")
}
