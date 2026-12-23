/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:48:05.545739
+ Revised: 	2026/12/22 02:54:16.797060
*/

//! A real toast under the test AppUserModelID, `com.breren.BountyBoard.test` (never the user's own id): registered by the
//! app's own start code (`start::register_app_id`, which also names this process), sent by the app's toast channel
//! (`WinRtToasts`), and looked for in Windows' notification history for that id, which holds only the toasts Windows
//! took. Windows drops, without a word, the toasts of an id it doesn't know, so `Show` succeeding proves nothing. The
//! toast pops up on the screen, so this is opt-in.
//!
//! Afterwards the toast is taken out of the action centre, and the test id's key is deleted when it wasn't there before
//! ([`TestIdKey`]).

use bounty_board::start::APP_ID_KEY;
use bounty_board::start::register_app_id;
use bounty_board_alerts::{Message, Notifier};
use bounty_board_core::TEST_APP_USER_MODEL_ID;
use bounty_board_notify::{ToastNotifier, toast::WinRtToasts};
use bounty_board_settings::Settings;
use bounty_board_windows::registry::{RegKey, Registry, WinRegistry, is_missing};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    core::{HSTRING, Result},
};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW},
};

/// The test id's key under `HKEY_CURRENT_USER` as it was before the test: deleted when the test ends if it wasn't
/// there. Windows resolves an AppUserModelID only from the user's own registry, so the test id is registered there, for
/// the test's length alone; the user's own id is never registered by a test.
struct TestIdKey {
    was_there: bool,
}

impl TestIdKey {
    fn now() -> Self {
        Self {
            was_there: key_exists(&format!(r"{APP_ID_KEY}\{TEST_APP_USER_MODEL_ID}")),
        }
    }
}

impl Drop for TestIdKey {
    fn drop(&mut self) {
        let path = format!(r"{APP_ID_KEY}\{TEST_APP_USER_MODEL_ID}");
        if self.was_there || !key_exists(&path) {
            return;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-ended path under the user's own hive, deleted with everything under it: the test id's only.
        let deleted = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide.as_ptr()) };
        assert_eq!(
            deleted, ERROR_SUCCESS,
            "the test id's key could not be deleted"
        );
    }
}

/// Whether the key at `path` under `HKEY_CURRENT_USER` is there; any error but "not there" fails the test.
fn key_exists(path: &str) -> bool {
    match WinRegistry::new().subkeys(RegKey::user(path)) {
        Ok(_) => true,
        Err(error) if is_missing(&error) => false,
        Err(error) => panic!("the key {path} can't be read: {error}"),
    }
}

/// How long Windows may take to put a toast in its history.
const HISTORY_WAIT: Duration = Duration::from_secs(15);

/// The id's toasts in the history whose title is `title`.
fn in_history(title: &str) -> Result<Vec<ToastNotification>> {
    let history = ToastNotificationManager::History()?.GetHistoryWithId(&id())?;
    let mut found = Vec::new();
    for toast in history {
        let texts = toast
            .Content()?
            .GetElementsByTagName(&HSTRING::from("text"))?;
        if texts.Length()? > 0 && texts.Item(0)?.InnerText()? == title {
            found.push(toast);
        }
    }
    Ok(found)
}

fn id() -> HSTRING {
    HSTRING::from(TEST_APP_USER_MODEL_ID)
}

/// What Windows says of the id's toasts: `Err` when it has them off. Before the id's first toast Windows may not know it
/// yet and answer nothing (`Element not found`), which is no refusal: that answer is kept, to be told if the toast
/// never shows.
fn allowed() -> std::result::Result<String, String> {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&id())
        .map_err(|error| format!("no notifier for {TEST_APP_USER_MODEL_ID}: {error}"))?;
    match notifier.Setting() {
        Ok(NotificationSetting::Enabled) => Ok("on".to_owned()),
        Ok(setting) => Err(format!(
            "Windows has the notifications of {TEST_APP_USER_MODEL_ID} off ({setting:?}): turn them on in Settings, \
             System, Notifications"
        )),
        Err(error) => Ok(format!("not known yet ({error})")),
    }
}

/// Wait until the history holds the toast titled `title`; `setting` is what Windows said of the id's toasts before.
fn shown(title: &str, setting: &str) -> Vec<ToastNotification> {
    let deadline = Instant::now() + HISTORY_WAIT;
    loop {
        let found = in_history(title).expect("the notification history can be read");
        if !found.is_empty() {
            return found;
        }
        assert!(
            Instant::now() < deadline,
            "Windows said it showed the toast, but its history for {TEST_APP_USER_MODEL_ID} doesn't hold it after \
             {HISTORY_WAIT:?}: it dropped it (its notifications were {setting} before; now {now:?})",
            now = allowed()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Take the test's toasts out of the action centre: all of the test id's, which only this test's scratch PC shows.
fn take_away(title: &str) {
    let history = ToastNotificationManager::History().expect("the notification history");
    history
        .ClearWithId(&id())
        .expect("the test's toasts cleared");
    let left = in_history(title).expect("the notification history can be read");
    assert!(
        left.is_empty(),
        "the test's toast is still in the action centre"
    );
}

#[test]
#[ignore = "desktop_real: a notification pops up on the screen; run alone, with nobody at the computer"]
fn test_a_toast_shows_under_the_apps_own_id() {
    let key = TestIdKey::now();
    register_app_id(TEST_APP_USER_MODEL_ID, APP_ID_KEY)
        .expect("the test id registered, as the start registers an id");
    let setting = allowed().unwrap_or_else(|why| panic!("{why}"));
    let title = format!("Bounty Board test {}", std::process::id());
    let message = Message {
        title: title.clone(),
        headlines: vec!["Store event · Vigo · Sat 4 Jan".to_owned()],
        body: String::new(),
        link: "https://example.com/event/5".to_owned(),
        image: String::new(),
    };
    ToastNotifier::new(Arc::new(WinRtToasts::new(TEST_APP_USER_MODEL_ID)))
        .send(&message, &Settings::default())
        .expect("Windows took the toast");
    let toasts = shown(&title, &setting);
    let launch = toasts[0]
        .Content()
        .and_then(|content| content.DocumentElement())
        .and_then(|toast| toast.GetAttribute(&HSTRING::from("launch")));
    take_away(&title); // before any check that could fail and leave it there
    drop(key);
    assert_eq!(toasts.len(), 1, "one toast for one message");
    let launch = launch.expect("the toast's XML");
    assert_eq!(
        launch,
        message.link.as_str(),
        "a click opens the event's page"
    );
}
