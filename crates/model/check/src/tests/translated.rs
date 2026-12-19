/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.943322
+ Revised: 	2026/12/19 22:59:03.612104
*/

//! The app in another language (Python's `tests/i18n/test_translated.py`, the parts outside the window and the
//! OS): alerts, store event history, labels built by the application and a reset settings file. Each test reads
//! its own translator, so the shared language other tests run in stays English; what reads
//! the shared one is in `tests/shared_language.rs`, a process of its own.

use bounty_board_alerts::AlertText;
use bounty_board_alerts::Tournament;
use bounty_board_core::events::FieldChange;
use bounty_board_core::money::Money;
use bounty_board_core::testing::regional;
use bounty_board_i18n::Translator;
use bounty_board_players::{field_error_in, player_field_label};
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use bounty_board_stores::StoreEvent;
use bounty_board_stores::fields::shown_value_in;
use bounty_board_stores::testing::store_event as fakes_event;
use jiff::civil::date;

use crate::board_filters::undated_label_in;

/// The bundled catalogues in `language`.
fn speaking(language: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(language);
    translator
}

/// Python's `store_event()` of this file: a lottery at Dragon Store, no place on the map.
fn store_event() -> StoreEvent {
    StoreEvent {
        id: 7,
        store_id: 3,
        store_name: "Dragon Store".to_owned(),
        series: "Store Tournament".to_owned(),
        address: "Rúa do Príncipe 1, Vigo".to_owned(),
        coordinates: None,
        entry_fee: Some(Money::new(500, "EUR")),
        lottery: true,
        ..fakes_event(7)
    }
}

#[test]
fn test_alerts_are_written_in_the_language_in_use() {
    let es = speaking("es");
    let text = AlertText::new(&es);
    let tournament = regional();
    let read = Tournament {
        id: 1,
        regional: &tournament,
        kind: "Regional",
    };
    let alert = text.new_regional(&read);
    assert!(
        alert.headline.starts_with("NUEVO REGIONAL:"),
        "{}",
        alert.headline
    );
    assert!(alert.detail.contains("Sede: "), "{}", alert.detail);
    assert!(text.reminder(&read, 0).headline.starts_with("PRONTO (HOY)"));
}

#[test]
fn test_store_alert_dates_and_places_in_the_language_in_use() {
    let de = speaking("de");
    let detail = AlertText::new(&de).new_store_event(&store_event()).detail;
    assert!(detail.contains("Wann: Sa. 10. Okt. 2026 17:00"), "{detail}");
    assert!(detail.contains("Plätze: 16 (Verlosung)"), "{detail}");
}

#[test]
fn test_summary_plural_in_another_language() {
    let fr = speaking("fr");
    let summary = AlertText::new(&fr).summary(&[], &[]);
    assert_eq!(summary.headline, "Suivi de 0 événement, 0 tournoi à venir");
}

#[test]
fn test_stored_values_are_shown_in_the_language_in_use() {
    let es = speaking("es");
    for (field, stored, shown) in [
        (
            "starts_at",
            "Sat 10 Oct 2026 17:00",
            "sáb 10 oct 2026 17:00",
        ),
        ("lottery", "yes", "sí"),
        ("cancelled", "no", "no"),
        ("entry_fee", "Free", "Gratis"),
        ("entry_fee", "€5", "€5"),
        ("address", "yes", "yes"),
        ("starts_at", "not a date", "not a date"),
        (
            "starts_at",
            "Mon 10 Oct 2026 17:00",
            "Mon 10 Oct 2026 17:00",
        ),
    ] {
        assert_eq!(
            shown_value_in(&es, field, stored),
            shown,
            "{field} {stored}"
        );
    }
}

#[test]
fn test_change_lines_translate_field_and_stored_values() {
    let es = speaking("es");
    let text = AlertText::new(&es);
    let change = |field: &str, old: &str, new: &str| FieldChange {
        field: field.to_owned(),
        old: old.to_owned(),
        new: new.to_owned(),
    };
    assert_eq!(
        text.change_line(&change("lottery", "no", "yes")),
        "Sorteo: no → sí"
    );
    assert_eq!(
        text.change_line(&change("venue", "", "Vigo")),
        "Sede: (vacío) → Vigo"
    );
}

#[test]
fn test_player_labels_and_errors_in_the_language_in_use() {
    let gl = speaking("gl");
    assert_eq!(player_field_label(&gl, "birth_date"), "Data de nacemento");
    let error = field_error_in(&gl, "email", "nope", date(2026, 1, 1));
    assert_eq!(
        error.as_deref(),
        Some("Escribe un correo como nome@exemplo.com")
    );
}

#[test]
fn test_undated_group_label_in_the_language_in_use() {
    assert_eq!(undated_label_in(&speaking("es")), "Fecha por confirmar");
}

#[test]
fn test_a_reset_settings_file_is_reported_in_the_language_in_use() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(&path, "{broken").unwrap();
    let repo = JsonSettingsRepository::open(&path);
    let said = repo
        .load_problem()
        .expect("a problem")
        .text(&speaking("es"));
    assert!(
        said.starts_with("El archivo de ajustes no se podía leer"),
        "{said}"
    );
    assert!(said.contains("settings.json.bad"), "{said}");
}
