/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:20.340436
+ Revised: 	2026/12/15 20:57:15.609810
*/

//! The world the use case tests run in (Python's `wired` fixture, the part this crate has): the events, players
//! and notification log in memory, a main channel and the players' email and Telegram, the TCG+ entries, the
//! dispatcher and the timed alerts. `check` stands in for `model/check`'s site check: it stores what the fake
//! site lists, sends the first run's summary and logs the alerts already due then, and later sends the changes'
//! alerts and the timed ones.

use crate::alert::Alert;
use crate::dispatch::{DispatchSetup, Dispatcher};
use crate::log::{NotificationRecord, Notifications};
use crate::notify::{Notifier, PersonalNotifier};
use crate::pictures::AlertPictures;
use crate::player_alerts::PlayerAlerts;
use crate::policy::{AlertPolicy, TournamentRead};
use crate::testing::{AlertsState, FakeEntries, FakeNotifier};
use crate::text::AlertText;
use crate::timed::TimedAlerts;
use bounty_board_core::clock::{Clock, local_date};
use bounty_board_core::diff::{diff_pages, diff_regionals};
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{EVENTS_URL, FakeClock, REG_URL, page, start};
use bounty_board_core::tracking::TrackedRegional;
use bounty_board_events::ports::Events;
use bounty_board_events::prizes::PrizeTable;
use bounty_board_events::testing::{MemoryUow, prize_pictures, prizes};
use bounty_board_players::{Player, SavedPlayers};
use bounty_board_settings::testing::FakeSettings;
use bounty_board_settings::{Settings, SettingsRepository, Switch};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub(super) type Uow = MemoryUow<AlertsState>;

/// Where a player gets their own alerts, as the Players tab fills it in.
#[derive(Default)]
pub(super) struct Contacts<'a> {
    pub email: &'a str,
    pub email_alerts: bool,
    pub alert_email: &'a str,
    pub chat: &'a str,
}

pub(super) struct World {
    pub uow: Uow,
    pub settings: Arc<FakeSettings>,
    pub clock: FakeClock,
    pub notifier: Arc<FakeNotifier>,
    pub player_email: Arc<FakeNotifier>,
    pub player_telegram: Arc<FakeNotifier>,
    pub entries: Arc<FakeEntries>,
    pub dispatcher: Arc<Dispatcher<Uow>>,
    pub timed: TimedAlerts<Uow>,
    pub players: SavedPlayers<Uow>,
    /// The prize table the fake site gives the tournament page.
    pub prizes: Mutex<PrizeTable>,
}

impl World {
    pub fn new() -> Self {
        let uow = MemoryUow::new(AlertsState::default());
        let settings = Arc::new(FakeSettings::new(Settings::default()));
        let clock = FakeClock::new(start());
        let notifier = Arc::new(FakeNotifier::new("fake"));
        let player_email = Arc::new(FakeNotifier::new("email"));
        let player_telegram = Arc::new(FakeNotifier::new("telegram"));
        let entries = Arc::new(FakeEntries::default());
        let personal: Vec<Arc<dyn PersonalNotifier>> =
            vec![player_email.clone(), player_telegram.clone()];
        let players = PlayerAlerts::new(uow.clone(), personal, entries.clone());
        let dispatcher = Dispatcher::new(
            uow.clone(),
            setup(&settings, &clock, vec![notifier.clone()]),
        )
        .with_players(Arc::new(players))
        .with_pictures(Arc::new(AlertPictures::new(uow.clone())));
        let dispatcher = Arc::new(dispatcher);
        let timed = TimedAlerts::new(uow.clone(), settings.clone(), Arc::new(clock.clone()));
        Self {
            players: SavedPlayers::new(uow.clone(), Arc::new(clock.clone())),
            uow,
            settings,
            clock,
            notifier,
            player_email,
            player_telegram,
            entries,
            dispatcher,
            timed,
            prizes: Mutex::new(prizes()),
        }
    }

    /// A dispatcher with only `notifiers`: no players, no pictures.
    pub fn plain_dispatcher(&self, notifiers: Vec<Arc<dyn Notifier>>) -> Dispatcher<Uow> {
        Dispatcher::new(
            self.uow.clone(),
            setup(&self.settings, &self.clock, notifiers),
        )
    }

    pub fn update(&self, mut change: impl FnMut(&mut Settings)) {
        self.settings.update(&mut change).unwrap();
    }

    /// One check of the fake site, listing `regionals` on the tournament page.
    pub fn check(&self, regionals: &[Regional]) {
        let now = self.clock.now();
        let mut work = self.uow.begin().unwrap();
        let first = work.events().is_empty().unwrap();
        let stored: Vec<_> = work
            .events()
            .stored_pages()
            .unwrap()
            .into_values()
            .collect();
        let pages = [page(REG_URL)];
        work.events()
            .apply_page_diff(&diff_pages(&stored, &pages), now)
            .unwrap();
        let stored = work.events().stored_regionals(REG_URL).unwrap();
        let previous: BTreeMap<i64, Regional> =
            stored.iter().map(|s| (s.id, s.regional.clone())).collect();
        let diff = diff_regionals(&stored, regionals);
        let new_ids = work.events().apply_regional_diff(&diff, now).unwrap();
        self.store_prizes(&mut work);
        work.commit().unwrap();
        if first {
            self.first_run(&pages, regionals);
            return;
        }
        let settings = self.settings.current();
        let policy = AlertPolicy {
            settings: &settings,
            today: local_date(now),
            text: AlertText::shared(),
        };
        let read = TournamentRead {
            diff: &diff,
            new_ids: &new_ids,
            previous: &previous,
        };
        let mut alerts = policy.regional_alerts(&read, "Regional").unwrap();
        alerts.extend(self.timed.due().unwrap());
        self.dispatcher.dispatch(alerts).unwrap();
    }

    /// Stores the prize table and pictures the fake site gives the tournament page.
    fn store_prizes(&self, work: &mut <Uow as UnitOfWorkFactory>::Work) {
        let table = self.prizes.lock().unwrap().clone();
        let prizes = bounty_board_events::ports::Prizes::prizes(work);
        prizes.replace(REG_URL, &table).unwrap();
        prizes.replace_pictures(REG_URL, &prize_pictures()).unwrap();
    }

    fn first_run(&self, pages: &[EventPage], regionals: &[Regional]) {
        let upcoming: Vec<(Regional, String)> = regionals
            .iter()
            .map(|r| (r.clone(), "Regional".to_owned()))
            .collect();
        let summary = AlertText::shared().summary(pages, &upcoming);
        self.dispatcher.dispatch(vec![summary]).unwrap();
        self.dispatcher.record(&self.timed.due().unwrap()).unwrap();
    }

    /// Every tournament, in the order first stored.
    pub fn tournaments(&self) -> Vec<TrackedRegional> {
        self.uow.begin().unwrap().events().regionals().unwrap()
    }

    /// A tracked tournament's ID (the fake site's one tournament).
    pub fn tournament(&self) -> i64 {
        self.check(&[bounty_board_core::testing::regional()]);
        self.tournaments()[0].id
    }

    /// The logged alerts, newest first.
    pub fn notifications(&self) -> Vec<NotificationRecord> {
        let mut work = self.uow.begin().unwrap();
        work.notifications().recent(200).unwrap()
    }

    /// A new player with these contacts, switched on where given.
    pub fn player(&self, contacts: &Contacts<'_>) -> Player {
        let id = self.players.add().unwrap().id.unwrap();
        let fields = [
            ("email", contacts.email),
            ("alert_email", contacts.alert_email),
            ("telegram_chat_id", contacts.chat),
        ];
        for (name, value) in fields.into_iter().filter(|(_, value)| !value.is_empty()) {
            self.players.set_field(id, name, value).unwrap();
        }
        if contacts.email_alerts {
            self.players
                .set_switch(id, "email_alerts", Switch::On)
                .unwrap();
        }
        if !contacts.chat.is_empty() {
            self.players
                .set_switch(id, "telegram_alerts", Switch::On)
                .unwrap();
        }
        self.players
            .all()
            .unwrap()
            .into_iter()
            .find(|p| p.id == Some(id))
            .unwrap()
    }

    pub fn going(&self, regional_id: i64, player: &Player) {
        let going = bounty_board_players::Going::Yes;
        self.players
            .set_going(regional_id, player.id.unwrap(), going)
            .unwrap();
    }
}

fn setup(
    settings: &Arc<FakeSettings>,
    clock: &FakeClock,
    notifiers: Vec<Arc<dyn Notifier>>,
) -> DispatchSetup {
    DispatchSetup {
        notifiers,
        settings: settings.clone(),
        clock: Arc::new(clock.clone()),
        fallback_link: EVENTS_URL.to_owned(),
    }
}

/// An alert about a tournament (Python's `_about_regional`).
pub(super) fn about_regional(regional_id: i64) -> Alert {
    Alert {
        regional_id: Some(regional_id),
        ..Alert::new(crate::AlertKind::Reminder, "SOON: Regional", "detail")
    }
}

/// The channels of every delivery of every logged alert.
pub(super) fn channels(record: &NotificationRecord) -> Vec<String> {
    record
        .deliveries
        .iter()
        .map(|d| d.channel.clone())
        .collect()
}

pub(super) fn id(player: &Player) -> i64 {
    player.id.unwrap()
}
