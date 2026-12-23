/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.182743
+ Revised: 	2026/12/16 03:56:13.524962
*/

//! The automatic entry rules' paths the use case tests pass by: rules that fail or panic, rules not due, no rule,
//! the sessions unreadable, a database failing while arming, and a rule that enters at once.

use super::auto_world::{World, asks};
use super::rules_setup::{Setup, habit_kinds};
use crate::{AutoEntryRule, EntryConditions, EntryError, RuleScope};
use bounty_board_core::failures::SecretVaultError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::StoreError;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tracing::Level;

fn failed() -> EntryError {
    EntryError::from(StoreError::Failed("disk full".to_owned()))
}

#[test]
fn unit_rules_that_fail_or_panic_are_logged_and_tried_again_later() {
    let world = World::new();
    world.auto.follow_rules(Box::new(|| Err(failed())));
    world.auto.rules_due();
    let (_, logged) = logs_at(Level::ERROR, || world.auto.apply_rules());
    assert!(
        logged.contains("applying the automatic entry rules failed: the database failed"),
        "{logged}"
    );
    world
        .auto
        .follow_rules(Box::new(|| panic!("a bug in the rules")));
    world.auto.rules_due();
    let (_, logged) = logs_at(Level::ERROR, || world.auto.apply_rules());
    assert!(logged.contains("a bug in the rules"), "{logged}");
}

#[test]
fn unit_rules_list_the_stores_and_log_what_they_save() {
    let setup = Setup::new();
    let stores = setup.rules.stores().unwrap();
    assert_eq!(stores.keys().copied().collect::<Vec<_>>(), [7, 8]);
    let (_, logged) = logs_at(Level::INFO, || setup.habit(&[0]));
    assert!(
        logged.contains("saved (store, store 7, 1 day(s), 1 type(s))"),
        "{logged}"
    );
    let gone = AutoEntryRule {
        id: Some(99),
        ..AutoEntryRule::new(setup.ran)
    };
    assert!(matches!(
        setup.rules.save(&gone),
        Err(EntryError::Store(StoreError::Missing(_)))
    ));
}

#[test]
fn unit_rules_wait_while_the_sessions_are_unreadable() {
    let setup = Setup::new();
    setup.habit(&[0]);
    setup.wired.vault.hook(Some(Arc::new(|_, _| {
        Some(Err(SecretVaultError("locked".to_owned())))
    })));
    let (armed, logged) = logs_at(Level::ERROR, || setup.rules.apply().unwrap());
    assert_eq!(armed, 0);
    assert!(
        logged.contains("the TCG+ sessions are unreadable"),
        "{logged}"
    );
}

#[test]
fn unit_a_rule_enters_at_once_when_registration_is_open_and_skips_a_questionnaire() {
    let setup = Setup::new();
    let open = EntryConditions::default();
    let asking = EntryConditions {
        questionnaire: asks(),
        ..EntryConditions::default()
    };
    setup.wired.api.with(|s| {
        s.conditions_for =
            BTreeMap::from([(1, open.clone()), (2, asking), (3, open.clone()), (4, open)]);
    });
    let rule = AutoEntryRule {
        scope: RuleScope::Store,
        store_id: Some(7),
        weekdays: [0, 2].into_iter().collect(),
        kinds: habit_kinds(),
        ..AutoEntryRule::new(setup.ran)
    };
    setup.rules.save(&rule).unwrap();
    let (entered, logged) = logs_at(Level::INFO, || setup.rules.apply().unwrap());
    assert_eq!(entered, 2);
    assert!(logged.contains("(registration was open)"), "{logged}");
    assert!(
        logged.contains("can't be armed (questionnaire)"),
        "{logged}"
    );
}

#[test]
fn unit_rules_wait_until_due_and_arming_nothing_tells_no_one() {
    let world = World::new();
    let heard: Arc<Mutex<usize>> = Arc::default();
    let hearing = Arc::clone(&heard);
    world
        .auto
        .subscribe(Box::new(move || *hearing.lock().unwrap() += 1));
    let applied: Arc<Mutex<usize>> = Arc::default();
    let applying = Arc::clone(&applied);
    world.auto.follow_rules(Box::new(move || {
        *applying.lock().unwrap() += 1;
        Ok(0)
    }));
    // due once at the start, then not until told
    world.auto.apply_rules();
    world.auto.apply_rules();
    assert_eq!(*applied.lock().unwrap(), 1);
    world.auto.rules_due();
    world.auto.apply_rules();
    assert_eq!((*applied.lock().unwrap(), *heard.lock().unwrap()), (2, 0));
}

#[test]
fn unit_no_rule_arms_nothing_and_a_database_failure_while_arming_is_raised() {
    let setup = Setup::new();
    assert_eq!(setup.rules.apply().unwrap(), 0);
    setup.habit(&[0]);
    let uow = setup.wired.uow.clone();
    *setup.wired.api.check_hook.lock().unwrap() = Some(Arc::new(move |_| {
        uow.fail_with(Some(StoreError::Failed("disk full".to_owned())));
    }));
    assert!(matches!(setup.rules.apply(), Err(EntryError::Store(_))));
}
