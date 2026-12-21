/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 00:07:16.996579
+ Revised: 	2026/12/21 14:16:46.172116
*/

//! What the app follows of its settings as they change: the language and the Detailed log switch, as `composition::build`
//! wires them. A test binary of its own: the language and the log level are the process's, so nothing else here may
//! read them meanwhile.

use bounty_board::{
    composition::follow_language,
    logging::{self, Asked},
};
use bounty_board_i18n::{Translator, t};
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use std::sync::Arc;

#[test]
fn test_a_settings_change_follows_language_and_detailed_log() {
    assert_eq!(logging::asked(), Asked::Nothing, "run without LOG_LEVEL");
    let folder = tempfile::tempdir().expect("a scratch folder");
    let settings: Arc<dyn SettingsRepository> = Arc::new(JsonSettingsRepository::open(
        folder.path().join("settings.json"),
    ));
    follow_language(&settings, None);
    logging::follow_detailed_log(&settings);
    assert_eq!(logging::level(), "info");
    let changed = settings.update(&mut |settings| {
        settings.language = "es".to_owned();
        settings.debug_log = true;
    });
    changed.expect("the settings saved");
    let spanish = Translator::bundled().keys("es")["tray.quit"].clone();
    assert_ne!(t("tray.quit"), "Quit");
    assert_eq!(t("tray.quit"), spanish);
    assert_eq!(logging::level(), "debug");
}
