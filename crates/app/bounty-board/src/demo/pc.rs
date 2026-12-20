/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.199713
+ Revised: 	2026/12/20 11:52:10.045163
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
    testing::{FakeAutostart, FakeBrowserCatalog},
};
use bounty_board_update::{
    Release, UpdateDownloader, UpdateError, UpdateInstaller, Watch,
    testing::{FakeUpdateDownloader, FakeUpdateInstaller},
};
use bounty_board_windows::tray::{TrayBackend, TrayMenu};
use serde_json::json;
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// The folder the app is "installed" in, in a world with [`Twist::NewVersion`].
pub const INSTALLED: &str = "installed_app";
/// An update's download stops halfway until this file is in the data folder, so the window can be looked at
/// meanwhile.
pub const FINISH_DOWNLOAD: &str = "finish_download";

pub fn channels(outside: &Arc<Outside>) -> Channels {
    let channel = |name| Arc::new(Noted::new(outside, name, FakeNotifier::new(name)));
    let (toast, email, telegram) = (channel("toast"), channel("email"), channel("telegram"));
    Channels {
        notifiers: vec![toast, email.clone(), telegram.clone()],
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
        tray: Arc::new(Noted::new(outside, "tray", StopSignal::new())),
        downloader: Arc::new(Noted::new(outside, "update download", download)),
        installer: Arc::new(Noted::new(outside, "update install", install)),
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

/// No icon: its thread waits to be stopped.
impl TrayBackend for Noted<StopSignal> {
    fn run(&self, _: TrayMenu) {
        let stop = self.note("show");
        while !stop.wait(Duration::from_secs(3600)) {}
    }

    fn relabel(&self) {
        self.note("relabel");
    }

    fn stop(&self) {
        self.inner.set();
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
