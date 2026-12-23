/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 16:34:47.971210
+ Revised: 	2026/12/22 02:54:17.394938
*/

//! The AppUserModelID keys the uninstaller deletes: the test id's, made by the tests on the scratch PC (`SCRATCH`, where the
//! test install's uninstaller is told to look), and the real app's, only ever
//! read.

use super::support::{SCRATCH, TEST_APP_USER_MODEL_ID, TEST_NAME};
use bounty_board_windows::registry::{RegKey, Registry, WinRegistry, is_missing};
use std::process::Command;

/// Where Windows keeps each AppUserModelID's name for its toasts, one key per id (the app's `start/app_id.rs`).
/// Written out here, never taken from the script, so a broken path there fails the tests.
pub const APP_ID_KEYS: &str = r"Software\Classes\AppUserModelId";

/// `id`'s key under [`APP_ID_KEYS`].
pub fn app_id_key(id: &str) -> String {
    format!(r"{APP_ID_KEYS}\{id}")
}

/// Whether `id`'s key is there.
pub fn app_id_key_exists(id: &str) -> bool {
    match WinRegistry::new().subkeys(RegKey::user(&app_id_key(id))) {
        Ok(_) => true,
        Err(error) if is_missing(&error) => false,
        Err(error) => panic!("the AppUserModelID key of {id} can't be read: {error}"),
    }
}

/// The test id's key on the scratch PC, as a path under `HKCU` (what `reg.exe` is given): where the test install's
/// uninstaller is told to look ([`SCRATCH`]'s `HKCU` part), never the user's own.
pub fn scratch_app_id_key(id: &str) -> String {
    format!(r"{SCRATCH}\HKCU\{APP_ID_KEYS}\{id}")
}

/// Whether `id`'s key is there on the scratch PC.
pub fn scratch_app_id_key_exists(id: &str) -> bool {
    match WinRegistry::scratch(SCRATCH).subkeys(RegKey::user(&format!(r"{APP_ID_KEYS}\{id}"))) {
        Ok(_) => true,
        Err(error) if is_missing(&error) => false,
        Err(error) => panic!("the scratch AppUserModelID key of {id} can't be read: {error}"),
    }
}

/// `id`'s key as `reg query /s` lists it, or `None` where it isn't there. Only read: the tests never write the real
/// app's key.
pub fn app_id_key_listing(id: &str) -> Option<String> {
    if !app_id_key_exists(id) {
        return None;
    }
    let path = format!(r"HKCU\{}", app_id_key(id));
    Some(reg(&["query", &path, "/s"]).expect("the key is listed"))
}

/// The test AppUserModelID's key, made as the app's start makes its own (a value), with a key below it, as the
/// uninstaller must delete a key with subkeys too. Deleted when dropped, if the uninstaller left it.
pub struct TestAppIdKey;

impl TestAppIdKey {
    pub fn make() -> Self {
        let path = format!(r"HKCU\{}", scratch_app_id_key(TEST_APP_USER_MODEL_ID));
        let below = format!(r"{path}\Below");
        for (key, name, data) in [
            (&path, "DisplayName", TEST_NAME),
            (&below, "Left", "by a test"),
        ] {
            reg(&["add", key, "/v", name, "/d", data, "/f"])
                .expect("the test AppUserModelID's key is made");
        }
        Self
    }
}

impl Drop for TestAppIdKey {
    fn drop(&mut self) {
        if !scratch_app_id_key_exists(TEST_APP_USER_MODEL_ID) {
            return;
        }
        let path = format!(r"HKCU\{}", scratch_app_id_key(TEST_APP_USER_MODEL_ID));
        if let Err(why) = reg(&["delete", &path, "/f"]) {
            eprintln!("the test AppUserModelID's key {path} is left: {why}");
        }
    }
}

/// Runs `reg.exe` with `args`: what it printed, or what it said on failing.
fn reg(args: &[&str]) -> Result<String, String> {
    let done = Command::new("reg.exe")
        .args(args)
        .output()
        .map_err(|error| format!("reg.exe can't start: {error}"))?;
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    if done.status.success() {
        Ok(said)
    } else {
        Err(format!(
            "{args:?}: {said}{}",
            String::from_utf8_lossy(&done.stderr)
        ))
    }
}
