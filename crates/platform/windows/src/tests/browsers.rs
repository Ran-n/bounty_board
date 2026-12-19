/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.875923
+ Revised: 	2026/12/16 01:03:14.113535
*/

//! The installed browsers from the registry, and opening a link in one (`tests/adapters/windows/test_windows.py`,
//! the browser cases).

use super::fakes::{MemoryRegistry, RecordingSpawner};
use crate::{
    browsers::{CLIENTS_KEY, COMMAND_KEY, DETACHED, RegistryBrowsers},
    registry::{Hive, RegKey},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{BrowserCatalog, InstalledBrowser};
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};
use tracing::Level;

/// Registers the browser `key` in `hive`: its display name and open command, each left out when `None`.
fn register(
    registry: &MemoryRegistry,
    hive: Hive,
    key: &str,
    (name, command): (Option<&str>, Option<&str>),
) {
    let entry = format!(r"{CLIENTS_KEY}\{key}");
    registry.key(RegKey::new(hive, &entry));
    if let Some(name) = name {
        registry.set(RegKey::new(hive, &entry), "", name);
    }
    if let Some(command) = command {
        registry.set(
            RegKey::new(hive, &format!(r"{entry}\{COMMAND_KEY}")),
            "",
            command,
        );
    }
}

fn exe(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, "").unwrap();
    path
}

fn browsers(registry: Arc<MemoryRegistry>) -> RegistryBrowsers {
    RegistryBrowsers::new(registry, RecordingSpawner::new())
}

fn firefox() -> InstalledBrowser {
    InstalledBrowser {
        key: "FF".to_owned(),
        name: "Firefox".to_owned(),
        executable: PathBuf::from(r"C:\x\firefox.exe"),
    }
}

fn browser(key: &str, name: &str, executable: &Path) -> InstalledBrowser {
    InstalledBrowser {
        key: key.to_owned(),
        name: name.to_owned(),
        executable: executable.to_path_buf(),
    }
}

#[test]
fn test_browsers_lists_both_hives_with_their_names() {
    let folder = tempfile::tempdir().unwrap();
    let (ff, gc) = (
        exe(folder.path(), "firefox.exe"),
        exe(folder.path(), "chrome.exe"),
    );
    let registry = MemoryRegistry::new();
    register(
        &registry,
        Hive::CurrentUser,
        "FIREFOX.EXE",
        (
            Some("Firefox"),
            Some(&format!("\"{}\" -osint -url \"%1\"", ff.display())),
        ),
    );
    register(
        &registry,
        Hive::LocalMachine,
        "Google Chrome",
        (
            Some("Google Chrome"),
            Some(&format!("{} -- %1", gc.display())),
        ),
    );
    assert_eq!(
        browsers(registry).installed(),
        [
            browser("FIREFOX.EXE", "Firefox", &ff),
            browser("Google Chrome", "Google Chrome", &gc)
        ]
    );
}

#[test]
fn regression_browser_names_and_commands_are_stripped_as_python_strips_them() {
    // Python's `str.strip` also strips U+001C-U+001F and Unicode's spaces from the registry's values.
    let folder = tempfile::tempdir().unwrap();
    let ff = exe(folder.path(), "firefox.exe");
    let registry = MemoryRegistry::new();
    register(
        &registry,
        Hive::CurrentUser,
        "FF",
        (
            Some("\u{1c}\u{3000}Firefox\u{1f}"),
            Some(&format!("\u{1e}\"{}\" %1\u{85}", ff.display())),
        ),
    );
    assert_eq!(
        browsers(registry).installed(),
        [browser("FF", "Firefox", &ff)]
    );
}

#[test]
fn test_browsers_the_same_key_in_both_hives_is_listed_once_from_hkcu() {
    let folder = tempfile::tempdir().unwrap();
    let (mine, shared) = (
        exe(folder.path(), "mine.exe"),
        exe(folder.path(), "shared.exe"),
    );
    let registry = MemoryRegistry::new();
    register(
        &registry,
        Hive::CurrentUser,
        "Brave",
        (
            Some("Brave (mine)"),
            Some(&format!("\"{}\"", mine.display())),
        ),
    );
    register(
        &registry,
        Hive::LocalMachine,
        "Brave",
        (Some("Brave"), Some(&format!("\"{}\"", shared.display()))),
    );
    assert_eq!(
        browsers(registry).installed(),
        [browser("Brave", "Brave (mine)", &mine)]
    );
}

#[test]
fn test_browsers_name_falls_back_to_the_key() {
    let folder = tempfile::tempdir().unwrap();
    let ff = exe(folder.path(), "firefox.exe");
    let registry = MemoryRegistry::new();
    register(
        &registry,
        Hive::CurrentUser,
        "FIREFOX.EXE",
        (None, Some(&format!("\"{}\"", ff.display()))),
    );
    assert_eq!(browsers(registry).installed()[0].name, "FIREFOX.EXE");
}

#[test]
fn test_browsers_skips_entries_without_a_usable_command() {
    let folder = tempfile::tempdir().unwrap();
    let ok = exe(folder.path(), "ok.exe");
    let registry = MemoryRegistry::new();
    let gone = format!("\"{}\"", folder.path().join("gone.exe").display());
    register(
        &registry,
        Hive::CurrentUser,
        "NoCommand",
        (Some("No command"), None),
    );
    register(
        &registry,
        Hive::CurrentUser,
        "Garbled",
        (Some("Garbled"), Some("not a program")),
    );
    register(
        &registry,
        Hive::CurrentUser,
        "Gone",
        (Some("Gone"), Some(&gone)),
    );
    register(
        &registry,
        Hive::CurrentUser,
        "Ok",
        (Some("Ok"), Some(&format!("\"{}\"", ok.display()))),
    );
    let keys: Vec<String> = browsers(registry)
        .installed()
        .into_iter()
        .map(|b| b.key)
        .collect();
    assert_eq!(keys, ["Ok"]);
}

#[test]
fn test_browsers_an_unreadable_hive_is_treated_as_empty() {
    let folder = tempfile::tempdir().unwrap();
    let gc = exe(folder.path(), "chrome.exe");
    let registry = MemoryRegistry::new();
    register(
        &registry,
        Hive::LocalMachine,
        "Google Chrome",
        (
            Some("Google Chrome"),
            Some(&format!("\"{}\"", gc.display())),
        ),
    );
    registry.broken.lock().unwrap().push(Hive::CurrentUser);
    let (found, logs) = logs_at(Level::WARN, || browsers(registry).installed());
    assert_eq!(
        found.into_iter().map(|b| b.key).collect::<Vec<_>>(),
        ["Google Chrome"]
    );
    assert!(
        logs.contains("could not read the browsers under HKCU"),
        "{logs}"
    );
}

#[test]
fn test_browsers_with_no_registry_entries_list_nothing() {
    assert_eq!(browsers(MemoryRegistry::new()).installed(), []);
}

#[test]
fn test_browser_launch_passes_the_url_as_its_own_argument() {
    let spawner = RecordingSpawner::new();
    let catalog = RegistryBrowsers::new(MemoryRegistry::new(), spawner.clone());
    let url = "https://x.test/a?b=1&c=2";
    catalog.launch(&firefox(), url).unwrap();
    let [launch] = spawner.starts().try_into().unwrap();
    assert_eq!(launch.argv(), [r"C:\x\firefox.exe", url]);
    assert_eq!(launch.flags, DETACHED);
    assert!(
        launch.env.is_none() && launch.cwd.is_none(),
        "no shell, nothing else changed"
    );
    // Python's close_fds=True is the system spawner's, which passes no program a handle of this one, the browser
    // included: tests/process.rs, regression_the_started_program_gets_no_handle_of_this_one.
}

#[test]
fn test_browser_launch_refuses_what_is_not_a_web_link() {
    // A link starting with "-" was read by the browser as a command-line flag, and any scheme was handed on.
    let links = [
        "--new-window",
        "-flag",
        "file:///C:/Windows/win.ini",
        "ms-msdt:/id",
        "javascript:alert(1)",
        "https://",
        "",
        " https://x.test",
    ];
    for url in links {
        let spawner = RecordingSpawner::new();
        let catalog = RegistryBrowsers::new(MemoryRegistry::new(), spawner.clone());
        let (error, logs) = logs_at(Level::DEBUG, || {
            catalog.launch(&firefox(), url).unwrap_err()
        });
        assert!(
            error.to_string().starts_with("Firefox: "),
            "{url:?}: {error}"
        );
        assert!(spawner.starts().is_empty(), "{url:?}");
        assert_eq!(logs.lines().count(), 1, "{url:?}: {logs}");
        assert!(
            logs.contains("WARN") && logs.contains("bounty_board::browsers"),
            "{logs}"
        );
        assert!(
            url.is_empty() || !logs.contains(url.trim()),
            "never the link in the log: {logs}"
        );
    }
}

#[test]
fn test_browser_launch_failure_names_the_browser() {
    let catalog = RegistryBrowsers::new(
        MemoryRegistry::new(),
        RecordingSpawner::failing(io::ErrorKind::NotFound),
    );
    let error = catalog.launch(&firefox(), "https://x.test").unwrap_err();
    let text = error.to_string();
    assert!(
        text.starts_with("Firefox: ") && text.contains("no such file"),
        "{text}"
    );
}

#[cfg(windows)]
#[test]
fn lifecycle_the_real_registry_lists_browsers_from_a_scratch_key() {
    use crate::registry::{Registry, ScratchKey};
    let folder = tempfile::tempdir().unwrap();
    let ff = exe(folder.path(), "firefox.exe");
    let scratch = ScratchKey::new("browsers");
    let registry = scratch.registry();
    let entry = format!(r"{CLIENTS_KEY}\FIREFOX.EXE");
    let command = format!(r"{entry}\{COMMAND_KEY}");
    scratch.create(Hive::CurrentUser, &command).unwrap();
    scratch
        .create(Hive::CurrentUser, &format!(r"{CLIENTS_KEY}\Broken"))
        .unwrap();
    registry.write(RegKey::user(&entry), "", "Firefox").unwrap();
    registry
        .write(
            RegKey::user(&command),
            "",
            &format!("\"{}\" -osint -url \"%1\"", ff.display()),
        )
        .unwrap();
    let catalog = RegistryBrowsers::new(Arc::new(registry), RecordingSpawner::new());
    assert_eq!(
        catalog.installed(),
        [browser("FIREFOX.EXE", "Firefox", &ff)]
    );
}

#[cfg(windows)]
#[test]
fn unit_the_real_registry_is_read_for_both_hives_and_never_written() {
    // Read only: the user's browsers are listed, nothing is changed.
    let catalog = RegistryBrowsers::new(
        Arc::new(crate::registry::WinRegistry::new()),
        RecordingSpawner::new(),
    );
    let found = catalog.installed();
    assert!(
        found.iter().all(|browser| browser.executable.is_file()),
        "{found:?}"
    );
}
