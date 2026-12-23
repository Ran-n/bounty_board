/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:58:31.052547
+ Revised: 	2026/12/19 22:58:31.052547
*/

//! What reads the language in use itself (Python's `tests/i18n/test_translated.py`): in a process of its own, since
//! switching it would change the words under every other test.

use bounty_board_core::money::Money;
use bounty_board_stores::testing::store_event;
use bounty_board_stores::{StoreEvent, fee_text, stored_fields};
use std::sync::{Mutex, PoisonError};

/// One test at a time: the language is the whole process's.
static LANGUAGE: Mutex<()> = Mutex::new(());

/// Runs `test` with `language` in use, then goes back to English.
fn speaking<T>(language: &str, test: impl FnOnce() -> T) -> T {
    assert_eq!(bounty_board_i18n::choose(language), language);
    let result = test();
    bounty_board_i18n::choose("en");
    result
}

#[test]
fn test_store_event_stored_values_do_not_depend_on_the_language() {
    let _one = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
    let event = StoreEvent {
        lottery: false,
        entry_fee: Some(Money::new(0, "EUR")),
        ..store_event(7)
    };
    let english = speaking("en", || stored_fields(&event));
    assert_eq!(speaking("ja", || stored_fields(&event)), english);
    let stored = |name: &str| {
        let (_, value) = english.iter().find(|(field, _)| *field == name).unwrap();
        value.as_str()
    };
    assert_eq!(stored("starts_at"), "Sat 10 Oct 2026 17:00");
    assert_eq!(stored("entry_fee"), "Free");
}

#[test]
fn test_free_entry_fee_in_the_language_in_use() {
    let _one = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
    let free = Money::new(0, "EUR");
    assert_eq!(speaking("it", || fee_text(Some(&free))), "Gratis");
    assert_eq!(speaking("it", || fee_text(None)), "");
    assert_eq!(speaking("en", || fee_text(Some(&free))), "Free");
}
