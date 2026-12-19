/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:21.947619
+ Revised: 	2026/12/15 21:06:10.725152
*/

//! `tests/application/test_players.py`: saved players added, edited field by field (validated), switched,
//! marked as going and deleted. The going marks are read back beside the tournaments a check stored, as the board
//! shows them (the board is `model/check`'s: C2 reads them through it).

use crate::player::Player;
use crate::ports::{Attendance, AttendanceStore, Going};
use crate::saved::{PlayerError, SavedPlayers};
use crate::testing::{HasPlayers, MemoryPlayers, PlayersState};
use bounty_board_core::events::Regional;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_events::ports::Events;
use bounty_board_events::testing::{
    EventsState, FakeEventSource, HasEvents, HasPrizes, MemoryEventStore, MemoryPrizeStore,
    MemoryUow, store_site,
};
use bounty_board_settings::Switch;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tracing::Level;

type Uow = MemoryUow<PlayersState>;

fn players() -> (SavedPlayers<Uow>, Uow) {
    let uow = MemoryUow::new(PlayersState::default());
    (
        SavedPlayers::new(uow.clone(), Arc::new(FakeClock::new(start()))),
        uow,
    )
}

fn id(player: &Player) -> i64 {
    player.id.unwrap()
}

#[test]
fn test_add_edit_and_list() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    players.set_field(ana, "first_name", "  Ana ").unwrap();
    players.set_field(ana, "bandai_id", "0123456789").unwrap();
    players.set_field(ana, "username", " ana_lago ").unwrap();
    players.set_field(ana, "phone_country", "es").unwrap();
    let [saved] = players.all().unwrap().try_into().unwrap();
    assert_eq!(saved.first_name, "Ana");
    assert_eq!(saved.bandai_id, "0123456789");
    assert_eq!(saved.username, "ana_lago");
    assert_eq!(saved.phone_country, "ES");
    assert_eq!(saved.phone_country_code(), "+34");
}

#[test]
fn test_invalid_value_is_rejected_and_nothing_saved() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    players.set_field(ana, "email", "ana@example.com").unwrap();
    let error = players.set_field(ana, "email", "ana@example").unwrap_err();
    assert!(
        matches!(&error, PlayerError::Invalid(text) if text.contains("email")),
        "{error}"
    );
    assert_eq!(players.all().unwrap()[0].email, "ana@example.com");
}

#[test]
fn test_birth_date_in_the_future_uses_the_app_clock() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    let year = bounty_board_core::clock::local_date(start()).year();
    let future = players.set_field(ana, "birth_date", &format!("{}-01-01", year + 1));
    assert!(matches!(future, Err(PlayerError::Invalid(text)) if text.contains("future")));
    players
        .set_field(ana, "birth_date", &format!("{}-01-01", year - 20))
        .unwrap();
}

#[test]
fn test_unknown_player() {
    let (players, _) = players();
    let error = players.set_field(404, "first_name", "Ghost").unwrap_err();
    assert_eq!(error, PlayerError::Unknown(404));
    assert_eq!(error.to_string(), "no player 404");
    let switched = players.set_switch(404, "email_alerts", Switch::On);
    assert_eq!(switched, Err(PlayerError::Unknown(404)));
}

#[test]
fn test_delete() {
    let (players, _) = players();
    let (ana, bo) = (players.add().unwrap(), players.add().unwrap());
    players.delete(id(&ana)).unwrap();
    let ids: Vec<i64> = players.all().unwrap().iter().map(id).collect();
    assert_eq!(ids, [id(&bo)]);
}

#[test]
fn test_personal_data_is_never_logged() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    let (saved, logged) = logs_at(Level::DEBUG, || {
        players.set_field(ana, "email", "secret.person@example.com")
    });
    saved.unwrap();
    assert!(
        !logged.contains("secret.person") && logged.contains("email saved"),
        "{logged}"
    );
}

/// The players beside the tournaments a check stored (Python's `wired` store, the part this crate reads).
#[derive(Debug, Clone, Default)]
struct Tracked {
    events: EventsState,
    players: MemoryPlayers,
}

impl HasEvents for Tracked {
    fn event_store(&mut self) -> &mut MemoryEventStore {
        &mut self.events.events
    }
}

impl HasPrizes for Tracked {
    fn prize_store(&mut self) -> &mut MemoryPrizeStore {
        &mut self.events.prizes
    }
}

impl HasPlayers for Tracked {
    fn player_store(&mut self) -> &mut MemoryPlayers {
        &mut self.players
    }
}

/// Every stored tournament with who is going to it, as the board shows them (`Board.regionals()`'s `going`; the
/// board itself is `model/check`'s).
fn board(uow: &MemoryUow<Tracked>) -> BTreeMap<i64, BTreeSet<i64>> {
    let mut work = uow.begin().unwrap();
    let mut going = AttendanceStore::all(work.attendance()).unwrap();
    let tournaments = work.events().regionals().unwrap();
    tournaments
        .iter()
        .map(|t| (t.id, going.remove(&t.id).unwrap_or_default()))
        .collect()
}

#[test]
fn test_going_marks_show_on_the_tournament_and_go_with_the_player() {
    let uow = MemoryUow::new(Tracked::default());
    let source = FakeEventSource::default();
    let other = Regional {
        organizer: "B".to_owned(),
        ..regional()
    };
    source.set(|site| {
        site.pages = Some(Ok(vec![page(REG_URL)]));
        site.regionals = BTreeMap::from([(REG_URL.to_owned(), Ok(vec![regional(), other]))]);
    });
    store_site(&uow, &source, start()).unwrap();
    let [first, second] = board(&uow)
        .into_keys()
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let players = SavedPlayers::new(uow.clone(), Arc::new(FakeClock::new(start())));
    let (ana, bo) = (id(&players.add().unwrap()), id(&players.add().unwrap()));
    players.set_going(first, ana, Going::Yes).unwrap();
    players.set_going(first, bo, Going::Yes).unwrap();
    players.set_going(second, bo, Going::Yes).unwrap();
    players.set_going(second, bo, Going::No).unwrap();
    assert_eq!(
        board(&uow),
        BTreeMap::from([
            (first, BTreeSet::from([ana, bo])),
            (second, BTreeSet::new())
        ])
    );
    players.delete(ana).unwrap();
    assert_eq!(board(&uow)[&first], BTreeSet::from([bo]));
}

#[test]
fn test_going_marks_are_logged_by_id_only() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    players.set_field(ana, "first_name", "Secretname").unwrap();
    let (marked, logged) = logs_at(Level::INFO, || players.set_going(4, ana, Going::Yes));
    marked.unwrap();
    assert!(
        logged.contains(&format!("player {ana} going to tournament 4")),
        "{logged}"
    );
    assert!(!logged.contains("Secretname"));
    let (_, unmarked) = logs_at(Level::INFO, || players.set_going(4, ana, Going::No));
    assert!(unmarked.contains(&format!("player {ana} not going to tournament 4")));
}

#[test]
fn test_switches_save_on_and_off() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    assert!(
        players
            .set_switch(ana, "email_alerts", Switch::On)
            .unwrap()
            .email_alerts
    );
    assert!(
        players
            .set_switch(ana, "telegram_alerts", Switch::On)
            .unwrap()
            .telegram_alerts
    );
    players
        .set_switch(ana, "email_alerts", Switch::Off)
        .unwrap();
    let [saved] = players.all().unwrap().try_into().unwrap();
    assert!(!saved.email_alerts && saved.telegram_alerts);
}

#[test]
fn regression_switch_refuses_a_field_that_is_not_on_off() {
    // `set_switch` used to write a bool into any field it was given, a text field included.
    for name in ["email", "first_name", "nope"] {
        let (players, _) = players();
        let ana = id(&players.add().unwrap());
        players.set_field(ana, "first_name", "Ana").unwrap();
        let error = players.set_switch(ana, name, Switch::On).unwrap_err();
        assert!(error.to_string().contains("on/off"), "{error}");
        assert_eq!(players.all().unwrap()[0].first_name, "Ana");
    }
}

#[test]
fn regression_set_field_rejects_names_that_are_not_editable_text_fields() {
    // "phone_country_code" (a property) raised a TypeError and "id"/"email_alerts" were saved as strings.
    for name in [
        "phone_country_code",
        "id",
        "email_alerts",
        "telegram_alerts",
        "nope",
    ] {
        let (players, _) = players();
        let ana = players.add().unwrap();
        let (refused, logged) = logs_at(Level::WARN, || players.set_field(id(&ana), name, "x"));
        let error = refused.unwrap_err();
        assert!(
            error
                .to_string()
                .contains("not an editable text player field")
        );
        assert_eq!(players.all().unwrap()[0], ana);
        assert!(logged.contains(name) && logged.contains("WARN"), "{logged}");
    }
}

#[test]
fn test_set_switch_rejection_is_logged() {
    let (players, _) = players();
    let ana = id(&players.add().unwrap());
    let (refused, logged) = logs_at(Level::WARN, || players.set_switch(ana, "email", Switch::On));
    assert!(refused.is_err());
    assert!(
        logged.contains("email") && logged.contains("WARN"),
        "{logged}"
    );
}

#[test]
fn unit_a_store_that_fails_is_a_player_error() {
    let (players, uow) = players();
    let failure = bounty_board_core::store::StoreError::Failed("locked".to_owned());
    uow.fail_with(Some(failure.clone()));
    let expected = Err(PlayerError::Store(failure));
    assert_eq!(players.all(), expected.clone().map(|_: ()| Vec::new()));
    assert_eq!(
        players.add(),
        expected.clone().map(|_: ()| Player::default())
    );
    assert_eq!(players.delete(1), expected.clone());
    assert_eq!(players.set_going(1, 1, Going::Yes), expected.clone());
    assert_eq!(
        players.set_field(1, "first_name", "A"),
        expected.clone().map(|_: ()| Player::default())
    );
}

#[test]
fn unit_going_reads_from_a_bool() {
    assert_eq!(Going::from(true), Going::Yes);
    assert_eq!(Going::from(false), Going::No);
}

#[test]
fn unit_saving_a_player_no_longer_stored_is_missing() {
    use crate::ports::{PlayerStore, Players};
    let (_, uow) = players();
    let mut work = uow.begin().unwrap();
    let ghost = Player {
        id: Some(9),
        ..Player::default()
    };
    assert!(work.players().save(&ghost).is_err());
    PlayerStore::delete(work.players(), 9).unwrap();
}
