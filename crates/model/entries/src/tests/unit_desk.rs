/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:13.478949
+ Revised: 	2026/12/20 15:29:13.478949
*/

//! What each event's entry row shows.

use crate::{
    ChipLook, EntryDesk, EntryOutcome, EntryRow, Lookups, PlayerChip, Question, QuestionKind,
    Questionnaire, Slot, habit_text,
};
use bounty_board_core::enlarged::{Moved, Turn};
use bounty_board_core::testing::start;
use bounty_board_i18n::Translator;
use bounty_board_players::Player;
use bounty_board_stores::testing::{madrid, store_event};
use bounty_board_stores::{Listed, StoreEvent};
use jiff::{SignedDuration, ToSpan};

const RAN: i64 = 1;
const ANA: i64 = 2;

/// Who is in and who is armed, by slot.
#[derive(Default)]
struct Known {
    entered: Vec<Slot>,
    armed: Vec<Slot>,
    unread: bool,
}

impl Lookups for Known {
    fn is_entered(&self, slot: Slot) -> Option<bool> {
        (!self.unread).then(|| self.entered.contains(&slot))
    }

    fn is_armed(&self, slot: Slot) -> bool {
        self.armed.contains(&slot)
    }
}

fn english() -> Translator {
    let tr = Translator::bundled();
    tr.choose("en");
    tr
}

fn player(id: i64, username: &str) -> Player {
    Player {
        id: Some(id),
        username: username.to_owned(),
        ..Player::default()
    }
}

fn desk() -> EntryDesk {
    let mut desk = EntryDesk::default();
    desk.set_players(vec![player(RAN, "ran"), player(ANA, "ana")]);
    desk
}

fn at(event_id: i64, player_id: i64) -> Slot {
    Slot::new(event_id, player_id)
}

fn row(desk: &EntryDesk, event: &StoreEvent, known: &Known) -> EntryRow {
    let listed = Listed {
        event,
        removed_at: None,
        now: start(),
    };
    desk.row(&listed, known, (&english(), &madrid()))
}

fn chips(desk: &EntryDesk, event: &StoreEvent, known: &Known) -> Vec<PlayerChip> {
    match row(desk, event, known) {
        EntryRow::Chips(chips) => chips,
        other => panic!("not chips: {other:?}"),
    }
}

fn opening() -> StoreEvent {
    let opens = start()
        .checked_add(SignedDuration::from_hours(1))
        .expect("in range");
    StoreEvent {
        registration_opens_at: Some(opens),
        ..store_event(1)
    }
}

#[test]
fn unit_an_event_that_is_over_cancelled_or_gone_has_no_row() {
    let cancelled = StoreEvent {
        cancelled: true,
        ..store_event(1)
    };
    let over = StoreEvent {
        starts_at: store_event(1)
            .starts_at
            .checked_sub(7.days())
            .expect("in range"),
        ..store_event(1)
    };
    for event in [&cancelled, &over] {
        assert_eq!(row(&desk(), event, &Known::default()), EntryRow::Nothing);
    }
    let gone = Listed {
        event: &store_event(1),
        removed_at: Some(start()),
        now: start(),
    };
    let shown = desk().row(&gone, &Known::default(), (&english(), &madrid()));
    assert_eq!(shown, EntryRow::Nothing);
}

#[test]
fn unit_with_nobody_signed_in_the_row_says_where_to() {
    let nobody = EntryDesk::default();
    let shown = row(&nobody, &store_event(1), &Known::default());
    assert_eq!(shown, EntryRow::SignInFirst);
}

#[test]
fn unit_a_chip_enters_or_withdraws_its_player() {
    let known = Known {
        entered: vec![at(1, ANA)],
        ..Known::default()
    };
    let shown = chips(&desk(), &store_event(1), &known);
    let [ran, ana] = shown.as_slice() else {
        panic!("{shown:?}");
    };
    assert_eq!((ran.slot, ran.look), (at(1, RAN), ChipLook::Enter));
    assert_eq!(
        (ran.text.as_str(), ran.hint.as_str()),
        ("ran", "Register ran on Bandai TCG+")
    );
    assert_eq!(ana.look, ChipLook::Entered);
    assert_eq!(
        (ana.text.as_str(), ana.hint.as_str()),
        (
            "ana registered",
            "ana is registered. Click to cancel their entry"
        )
    );
    assert!(ana.look.is_on() && !ran.look.is_on());
    let unread = Known {
        unread: true,
        ..known
    };
    let looks = chips(&desk(), &store_event(1), &unread);
    assert!(looks.iter().all(|chip| chip.look == ChipLook::Enter));
}

#[test]
fn unit_before_the_opening_a_chip_is_an_alarm() {
    let known = Known {
        armed: vec![at(1, ANA)],
        ..Known::default()
    };
    let shown = chips(&desk(), &opening(), &known);
    let [ran, ana] = shown.as_slice() else {
        panic!("{shown:?}");
    };
    assert_eq!((ran.look, ran.text.as_str()), (ChipLook::Arm, "ran"));
    assert!(
        ran.hint
            .starts_with("Enter ran the moment registration opens (")
            && ran.hint.contains("13:00"),
        "{}",
        ran.hint
    );
    assert_eq!(ana.look, ChipLook::Armed);
    assert!(
        ana.text.starts_with("ana · ") && ana.text.ends_with("13:00"),
        "{}",
        ana.text
    );
    assert!(ana.hint.starts_with("Armed: ana is entered at "));
    let entered = Known {
        entered: vec![at(1, RAN)],
        ..known
    };
    let looks = chips(&desk(), &opening(), &entered);
    assert_eq!(looks[0].look, ChipLook::Entered, "in, whatever opens");
    let open = StoreEvent {
        registration_opens_at: Some(start()),
        ..store_event(1)
    };
    let looks = chips(&desk(), &open, &entered);
    assert_eq!(looks[1].look, ChipLook::Enter, "open from that very second");
}

#[test]
fn unit_each_look_has_a_name() {
    let looks = [
        ChipLook::Enter,
        ChipLook::Entered,
        ChipLook::Arm,
        ChipLook::Armed,
    ];
    assert_eq!(
        looks.map(ChipLook::as_str),
        ["enter", "entered", "arm", "armed"]
    );
}

#[test]
fn unit_a_player_has_one_request_at_a_time_and_their_chip_says_it() {
    let mut desk = desk();
    assert!(desk.start(at(1, RAN)));
    assert!(!desk.start(at(1, RAN)), "one is under way");
    assert!(desk.start(at(2, RAN)), "another event is another entry");
    let shown = chips(&desk, &store_event(1), &Known::default());
    assert!(shown[0].busy && !shown[1].busy);
    assert_eq!(shown[0].text, "ran…");
    desk.finish(at(1, RAN));
    assert!(!desk.is_busy(at(1, RAN)) && desk.is_busy(at(2, RAN)));
}

#[test]
fn unit_withdrawing_is_asked_first_in_place_of_the_chips() {
    let mut desk = desk();
    desk.ask_to_withdraw(at(1, RAN));
    desk.ask_to_withdraw(at(1, ANA));
    let asked = EntryRow::Confirm {
        slot: at(1, ANA),
        name: "ana".to_owned(),
        busy: false,
    };
    assert_eq!(row(&desk, &store_event(1), &Known::default()), asked);
    assert_eq!(
        chips(&desk, &store_event(2), &Known::default()).len(),
        2,
        "the other event keeps its chips"
    );
    desk.stop_asking(at(1, ANA));
    assert_eq!(chips(&desk, &store_event(1), &Known::default()).len(), 2);
}

#[test]
fn unit_a_questionnaire_takes_the_place_of_the_chips_until_it_goes() {
    let questions = vec![
        Question::new(1, QuestionKind::Text, "Deck?").required(),
        Question::new(2, QuestionKind::Number, "Age"),
    ];
    let mut desk = desk();
    desk.ask_to_withdraw(at(1, ANA));
    desk.answer(at(1, RAN), Questionnaire::new(questions, ""));
    let shown = EntryRow::Asks {
        slot: at(1, RAN),
        name: "ran".to_owned(),
        busy: false,
    };
    assert_eq!(row(&desk, &store_event(1), &Known::default()), shown);
    assert_eq!(desk.form(at(1, RAN)).expect("a form").place(), (1, 2));
    assert_eq!(desk.go(at(1, RAN), Turn::Next), Moved::Yes);
    assert_eq!(desk.go(at(1, RAN), Turn::Next), Moved::No);
    assert_eq!(desk.go(at(1, ANA), Turn::Next), Moved::No, "asked nothing");
    desk.form_to_fill(at(1, RAN)).expect("a form").set(2, "17");
    assert!(desk.start(at(1, RAN)));
    assert!(
        desk.form_to_fill(at(1, RAN)).is_none(),
        "it is on its way as it is"
    );
    assert_eq!(desk.go(at(1, RAN), Turn::Previous), Moved::No);
    desk.finish(at(1, RAN));
    desk.drop_answers(at(1, RAN));
    assert!(desk.form(at(1, RAN)).is_none());
}

#[test]
fn unit_a_player_not_saved_yet_has_no_chip() {
    let mut desk = desk();
    desk.set_players(vec![Player::default(), player(ANA, "ana")]);
    assert_eq!(chips(&desk, &store_event(1), &Known::default()).len(), 1);
    assert_eq!(desk.player(at(1, ANA)), desk.players().last());
    assert_eq!(desk.player(at(1, RAN)), None);
}

#[test]
fn unit_the_weekly_shortcut_names_the_day_on_the_store_s_clock() {
    let event = store_event(1);
    let text = habit_text(&english(), "ran", &event);
    assert_eq!(text, "Enter ran here every Saturday");
    let sunday = StoreEvent {
        starts_at: event.starts_at.checked_add(1.day()).expect("in range"),
        ..event
    };
    let text = habit_text(&english(), "ran", &sunday);
    assert_eq!(text, "Enter ran here every Sunday");
}

/// What each outcome is told as, and what follows it.
#[test]
fn unit_every_outcome_is_news_or_a_problem_and_some_go_on() {
    use EntryOutcome as O;
    for outcome in [O::Registered, O::Waitlisted, O::Cancelled] {
        assert!(outcome.is_news() && !outcome.finishes_on_site() && !outcome.keeps_answers());
    }
    for outcome in [O::MissingAnswers, O::TimeClash, O::Refused] {
        assert!(!outcome.is_news() && !outcome.finishes_on_site() && outcome.keeps_answers());
    }
    assert!(O::NeedsSite.finishes_on_site() && O::NeedsAddress.finishes_on_site());
}
