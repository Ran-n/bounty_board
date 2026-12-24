/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.092311
+ Revised: 	2026/12/24 19:21:28.824074
*/

//! The script itself: the app's names, its languages, an install for all users named as `bounty-board-asset-name` says.

use super::support::{PUBLISHER, script};
use bounty_board_core::APP_USER_MODEL_ID;
use bounty_board_release::package::inno::Installer;
use bounty_board_update::names::{TARGET, installer_name};
use bounty_board_windows::{
    autostart::{RUN_KEY, VALUE_NAME},
    installed::{APP_ID, APP_SUBFOLDER, RUNNING_MUTEX},
    packaged::EXECUTABLE,
};
use std::{collections::BTreeMap, fs, path::Path};

fn text() -> String {
    fs::read_to_string(script()).expect("the script")
}

fn defines() -> BTreeMap<String, String> {
    text()
        .lines()
        .filter_map(|line| {
            let (name, value) = line.trim().strip_prefix("#define ")?.split_once(' ')?;
            let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
            Some((name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[test]
fn test_the_scripts_names_are_the_apps() {
    let names = defines();
    assert_eq!(
        names["AppId"],
        format!("{{{APP_ID}"),
        "a literal {{ is doubled in Inno Setup"
    );
    assert_eq!(names["AppMutex"], RUNNING_MUTEX);
    assert_eq!(names["AppSubfolder"], APP_SUBFOLDER);
    assert_eq!(names["AppExe"], EXECUTABLE);
    assert_eq!(
        (names["RunKey"].as_str(), names["RunValue"].as_str()),
        (RUN_KEY, VALUE_NAME)
    );
    assert_eq!(
        names["AppUserModelId"], APP_USER_MODEL_ID,
        "Windows shows the app's toasts in its Start menu entry's name"
    );
    let text = text();
    let entries: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("Name: \"{auto"))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|line| line.contains("AppUserModelID: \"{#AppUserModelId}\"")),
        "{entries:#?}"
    );
}

/// The app's languages: its locale files, by name.
fn app_locales() -> Vec<String> {
    let locales = super::support::root()
        .join("crates")
        .join("model")
        .join("i18n")
        .join("locales");
    let mut app: Vec<String> = fs::read_dir(locales)
        .expect("the locales")
        .map(|entry| {
            entry
                .expect("a locale")
                .path()
                .file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    app.sort_unstable();
    app
}

#[test]
fn test_the_installer_speaks_every_language_the_app_does() {
    let text = text();
    let mut languages: Vec<&str> = text
        .lines()
        .filter_map(|line| {
            Some(
                line.strip_prefix("Name: \"")?
                    .split_once("\"; MessagesFile:")?
                    .0,
            )
        })
        .collect();
    languages.sort_unstable();
    let app = app_locales();
    assert_eq!(languages, app);
    for line in text
        .lines()
        .filter(|line| line.contains("MessagesFile: \"") && !line.contains("compiler:"))
    {
        let own = line
            .split("MessagesFile: \"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("a file");
        assert!(
            script().with_file_name(own).is_file(),
            "{own} is shipped beside the script"
        );
    }
}

#[test]
fn test_it_installs_for_all_users_unless_told_and_an_update_keeps_the_mode() {
    let text = text();
    for setting in [
        "PrivilegesRequired=admin",
        // Without `dialog` Setup ignores the next one, and an update would install a second copy.
        "PrivilegesRequiredOverridesAllowed=dialog",
        "UsePreviousPrivileges=yes",
        r"DefaultDirName={autopf}\{#AppName}",
    ] {
        assert!(text.lines().any(|line| line == setting), "{setting}");
    }
    assert!(text.contains("OutputBaseFilename={#OutputName}"));
    let script = script();
    let (binary, icon, dist) = (
        Path::new("app.exe"),
        Path::new("app.ico"),
        Path::new("dist"),
    );
    let installer = Installer {
        script: &script,
        binary,
        icon,
        dist,
        version: "1.2.3-rc.1",
    };
    let arguments = installer.arguments();
    assert!(arguments.contains(&format!(
        "/DOutputName=bounty-board-1.2.3-rc.1-{TARGET}-setup"
    )));
    assert!(
        arguments.contains(&"/DAppNumericVersion=1.2.3".to_owned()),
        "Windows' version fields take numbers only"
    );
    assert_eq!(
        installer.setup_name(),
        installer_name("1.2.3-rc.1", TARGET),
        "the name bounty-board-asset-name gives"
    );
}

#[test]
fn regression_installed_apps_names_breren_as_the_publisher_as_the_programs_properties_do() {
    // The setup said `AppPublisher=Ran#` while the program's version resource says `CompanyName=Breren`.
    let text = text();
    let setting = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_else(|| panic!("{name} is set"))
            .to_owned()
    };
    assert_eq!(setting("AppPublisher"), PUBLISHER);
    assert_eq!(setting("AppPublisherURL"), "https://breren.com");
    assert_eq!(
        setting("AppCopyright"),
        "Copyright (C) 2026 Ran#",
        "the person stays the author"
    );
    let resource = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/bounty-board/build.rs"),
    )
    .expect("the app's build script");
    assert!(
        resource.contains(&format!("resource.set(\"CompanyName\", \"{PUBLISHER}\");")),
        "the program's properties name the same company"
    );
}
