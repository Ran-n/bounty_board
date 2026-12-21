/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.825140
+ Revised: 	2026/12/21 15:43:59.750106
*/

//! The language the app speaks, as `composition::build` wires it (`tests/i18n/test_translated.py`, the container's
//! case): the system's unless the settings name another, applied at every change and saved for the next start. A test
//! binary of its own: the language is the process's, so nothing else here may read it meanwhile.

use bounty_board::composition::follow_language;
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use std::{sync::Arc, time::Duration};

#[test]
fn test_the_language_is_saved_and_applied_on_every_change() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("settings.json");
    let repo = Arc::new(JsonSettingsRepository::open(path.clone()));
    let settings: Arc<dyn SettingsRepository> = repo.clone();
    follow_language(&settings, Some("es_ES"));
    assert_eq!(bounty_board_i18n::language(), "es");
    settings
        .update(&mut |settings| settings.language = "de".to_owned())
        .expect("saved");
    assert_eq!(bounty_board_i18n::language(), "de");
    // the file is written in the background: wait for it before the next start reads it
    assert!(repo.flush(Duration::from_secs(10)));
    let text = std::fs::read_to_string(&path).expect("written");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(saved["language"], "de");
    let next_start: Arc<dyn SettingsRepository> = Arc::new(JsonSettingsRepository::open(path));
    follow_language(&next_start, Some("es_ES")); // the next start, on the same system
    assert_eq!(bounty_board_i18n::language(), "de");
    settings
        .update(&mut |settings| settings.language = bounty_board_i18n::SYSTEM.to_owned())
        .expect("saved");
    assert_eq!(bounty_board_i18n::language(), "es");
    settings.close();
    next_start.close();
}
