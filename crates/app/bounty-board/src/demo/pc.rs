/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.199713
+ Revised: 	2026/12/21 00:28:46.159370
*/

//! The made-up PC: where alerts arrive, the start-at-logon entry, the browsers, the tray and the updates' files.

use super::{
    Twist,
    outside::{Noted, Outside},
};
use crate::{
    composition::{Channels, System},
    paths::DataFolder,
};
use bounty_board_alerts::{
    Batching, ChatFinder, Message, Notifier, NotifyError, PersonalNotifier, testing::FakeNotifier,
};
use bounty_board_core::stop::StopSignal;
use bounty_board_settings::{
    Autostart, BrowserCatalog, BrowserLaunchError, InstalledBrowser, Settings,
    ports::FolderOpener,
    testing::{FakeAutostart, FakeBrowserCatalog, FakeFolders},
};
use bounty_board_update::{
    Release, UpdateDownloader, UpdateError, UpdateInstaller, Watch,
    testing::{FakeUpdateDownloader, FakeUpdateInstaller},
};
use bounty_board_windows::tray::{TrayBackend, TrayMenu};
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The folder the app is "installed" in, in a world with [`Twist::NewVersion`].
pub const INSTALLED: &str = "installed_app";
/// An update's download stops halfway until this file is in the data folder, so the window can be looked at
/// meanwhile.
pub const FINISH_DOWNLOAD: &str = "finish_download";

/// Where alerts arrive: the three channels the settings switch, and one always on that writes each batch down, as the
/// Python app's desktop world does, so a check that finds something never warns that nobody was told.
pub fn channels(outside: &Arc<Outside>) -> Channels {
    let channel = |name| Arc::new(Noted::new(outside, name, FakeNotifier::new(name)));
    let (toast, email, telegram) = (channel("toast"), channel("email"), channel("telegram"));
    let sent = Arc::new(Noted::new(outside, "sent", Sent));
    Channels {
        notifiers: vec![toast, email.clone(), telegram.clone(), sent],
        personal: vec![email, telegram],
        chat_finder: Arc::new(Noted::new(outside, "telegram chat", Chat)),
    }
}

pub fn system(outside: &Arc<Outside>, folder: &DataFolder, twists: &[Twist]) -> System {
    let installed = twists.contains(&Twist::NewVersion);
    let app = installed.then(|| folder.root().join(INSTALLED));
    let browsers = ["Firefox", "Vivaldi"].map(|name| InstalledBrowser {
        key: name.to_owned(),
        name: name.to_owned(),
        executable: PathBuf::from(format!("{name}.exe")),
    });
    let browsers = FakeBrowserCatalog::new(browsers.into());
    let logon = FakeAutostart::default();
    let download = Held {
        finish: folder.root().join(FINISH_DOWNLOAD),
        inner: FakeUpdateDownloader::default(),
    };
    let install = FakeUpdateInstaller::new(app);
    System {
        autostart: Arc::new(Noted::new(outside, "start at logon", logon)),
        browsers: Arc::new(Noted::new(outside, "browser", browsers)),
        tray: Arc::new(Noted::new(outside, "tray", FakeTray::default())),
        downloader: Arc::new(Noted::new(outside, "update download", download)),
        installer: Arc::new(Noted::new(outside, "update install", install)),
        folders: Arc::new(Noted::new(outside, "folder", FakeFolders::default())),
    }
}

impl Notifier for Noted<FakeNotifier> {
    fn channel(&self) -> &str {
        self.inner.channel()
    }

    fn batching(&self) -> Batching {
        self.inner.batching()
    }

    /// As the real channel of that name: by the settings.
    fn is_enabled(&self, settings: &Settings) -> bool {
        match self.inner.channel() {
            "toast" => settings.toast_enabled,
            "email" => settings.email.enabled,
            _ => settings.telegram.enabled,
        }
    }

    fn send(&self, message: &Message, settings: &Settings) -> Result<(), NotifyError> {
        self.note(json!({"title": message.title, "body": message.body}))
            .send(message, settings)
    }
}

impl PersonalNotifier for Noted<FakeNotifier> {
    fn send_to(
        &self,
        address: &str,
        message: &Message,
        settings: &Settings,
    ) -> Result<(), NotifyError> {
        self.note(json!({"to": address, "title": message.title, "body": message.body}))
            .send_to(address, message, settings)
    }

    fn main_address(&self, settings: &Settings) -> String {
        self.inner.main_address(settings)
    }
}

/// A channel that is always on and only writes down what it was given.
struct Sent;

impl Notifier for Noted<Sent> {
    fn channel(&self) -> &str {
        "test"
    }

    fn batching(&self) -> Batching {
        Batching::Together
    }

    fn is_enabled(&self, _: &Settings) -> bool {
        true
    }

    fn send(&self, message: &Message, _: &Settings) -> Result<(), NotifyError> {
        self.note(json!({"title": message.title, "body": message.body}));
        Ok(())
    }
}

/// The chat the user wrote to the bot from.
struct Chat;

impl ChatFinder for Noted<Chat> {
    fn find_chat_id(&self) -> Result<String, NotifyError> {
        self.note("who wrote to the bot");
        Ok("5".to_owned())
    }
}

impl Autostart for Noted<FakeAutostart> {
    fn is_enabled(&self) -> io::Result<bool> {
        self.note("read").is_enabled()
    }

    fn enable(&self) -> io::Result<()> {
        self.note("write").enable()
    }

    fn disable(&self) -> io::Result<()> {
        self.note("delete").disable()
    }
}

impl BrowserCatalog for Noted<FakeBrowserCatalog> {
    fn installed(&self) -> Vec<InstalledBrowser> {
        self.note("which are installed").installed()
    }

    fn launch(&self, browser: &InstalledBrowser, url: &str) -> Result<(), BrowserLaunchError> {
        self.note(json!({"browser": browser.key, "url": url}))
            .launch(browser, url)
    }
}

/// No icon: its thread waits to be stopped. It keeps the menu it was given, so a relabelling writes down the words the
/// menu would show at that moment, in the language in use then.
#[derive(Default)]
pub struct FakeTray {
    stop: StopSignal,
    menu: Mutex<Option<TrayMenu>>,
}

impl FakeTray {
    /// The menu's words now, by entry; none before the icon was shown.
    fn labels(&self) -> Value {
        let menu = self.menu.lock().unwrap_or_else(PoisonError::into_inner);
        let labels = menu.iter().flat_map(TrayMenu::labels);
        Value::Object(
            labels
                .map(|(id, label)| (id.to_owned(), label.into()))
                .collect(),
        )
    }
}

impl TrayBackend for Noted<FakeTray> {
    fn run(&self, menu: TrayMenu) {
        let tray = self.note("show");
        *tray.menu.lock().unwrap_or_else(PoisonError::into_inner) = Some(menu);
        while !tray.stop.wait(Duration::from_secs(3600)) {}
    }

    fn relabel(&self) {
        self.note(json!({"relabel": self.inner.labels()}));
    }

    fn stop(&self) {
        self.inner.stop.set();
    }
}

/// A download that stops halfway until the test lets it go on.
struct Held {
    finish: PathBuf,
    inner: FakeUpdateDownloader,
}

impl UpdateDownloader for Noted<Held> {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        let held = self.note(release.version.to_string());
        for done in [0, 250, 500] {
            (watch.progress)(done, Some(1000));
        }
        while !held.finish.exists() && !watch.stop.wait(Duration::from_millis(50)) {}
        held.inner.download(release, target_dir, watch)
    }
}

impl FolderOpener for Noted<FakeFolders> {
    /// Only which of the app's folders: the scratch folder's path is this PC's.
    fn open(&self, folder: &Path) -> io::Result<()> {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        self.note(json!({"opened": name})).open(folder)
    }
}

impl UpdateInstaller for Noted<FakeUpdateInstaller> {
    fn app_folder(&self) -> Option<PathBuf> {
        self.inner.app_folder()
    }

    fn can_write(&self, folder: &Path) -> bool {
        self.inner.can_write(folder)
    }

    fn leftovers(&self) -> Vec<PathBuf> {
        self.inner.leftovers()
    }

    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        self.note(json!({"from": old_version}))
            .start(prepared, target, old_version)
    }
}
