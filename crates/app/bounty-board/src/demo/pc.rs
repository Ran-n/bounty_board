/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:25:20.199713
+ Revised: 	2026/12/23 18:39:10.305171
*/

//! The made-up PC: where alerts arrive, the start-at-logon entry, the browsers, the tray and the updates' files.

use super::{
    Twist,
    outside::{Noted, Outside},
    release::{self, Signer},
    web::NEW_VERSION,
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
    FolderAccess, Release, Reopen, UpdateDownloader, UpdateError, UpdateInstaller, Watch,
    names::Build, testing::FakeUpdateInstaller,
};
#[cfg(windows)]
use bounty_board_windows::tray::SystemTray;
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
    // A release build in its app folder, as a person runs it, unless the world runs from source.
    let app = (!twists.contains(&Twist::FromSource)).then(|| folder.root().join(INSTALLED));
    let browsers = ["Firefox", "Vivaldi"].map(|name| InstalledBrowser {
        key: name.to_owned(),
        name: name.to_owned(),
        executable: PathBuf::from(format!("{name}.exe")),
    });
    let browsers = FakeBrowserCatalog::new(browsers.into());
    let logon = FakeAutostart::default();
    let signer = if twists.contains(&Twist::DamagedDownload) {
        Signer::Damaged
    } else {
        Signer::Trusted
    };
    let download = Held {
        finish: folder.root().join(FINISH_DOWNLOAD),
        inner: Box::new(release::downloader(NEW_VERSION, signer)),
    };
    let install = FakeUpdateInstaller::new(app);
    System {
        autostart: Arc::new(Noted::new(outside, "start at logon", logon)),
        browsers: Arc::new(Noted::new(outside, "browser", browsers)),
        tray: tray(outside, twists),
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

/// The tray: none in sight, or with [`Twist::Tray`] the real icon, its menu written down as it is shown.
fn tray(outside: &Arc<Outside>, twists: &[Twist]) -> Arc<dyn TrayBackend> {
    #[cfg(windows)]
    if twists.contains(&Twist::Tray) {
        let real = SystemTray::new();
        return Arc::new(Noted::new(outside, "tray", real));
    }
    Arc::new(Noted::new(outside, "tray", FakeTray::default()))
}

/// The words of `menu`, by entry.
fn labels_of(menu: &TrayMenu) -> Value {
    let labels = menu.labels().into_iter();
    Value::Object(
        labels
            .map(|(id, label)| (id.to_owned(), label.into()))
            .collect(),
    )
}

/// The real icon: the words of its menu, in their order, are written down as it is shown.
#[cfg(windows)]
impl TrayBackend for Noted<SystemTray> {
    fn run(&self, menu: TrayMenu) {
        let shown: Vec<String> = menu.labels().into_iter().map(|(_, label)| label).collect();
        self.note(json!({"show": shown})).run(menu);
    }

    fn relabel(&self) {
        self.note("relabel").relabel();
    }

    fn stop(&self) {
        self.inner.stop();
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
        menu.as_ref().map_or_else(|| json!({}), labels_of)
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

/// A download that stops halfway until the test lets it go on, then proves the build as the app's own downloader does.
struct Held {
    finish: PathBuf,
    inner: Box<dyn UpdateDownloader>,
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

    /// Checked as the app's own downloader checks it: the held download keeps the same proof beside the program.
    fn recheck(&self, version: &str, program: &Path) -> Result<(), UpdateError> {
        self.inner.inner.recheck(version, program)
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

    fn build(&self) -> Build {
        self.inner.build()
    }

    fn access(&self, folder: &Path) -> FolderAccess {
        self.inner.access(folder)
    }

    fn leftovers(&self) -> Vec<PathBuf> {
        self.inner.leftovers()
    }

    fn settle(&self, version: &str) {
        self.inner.settle(version);
    }

    /// No demo copy was swapped by an older updater.
    fn swapped(&self, version: &str) -> bool {
        self.inner.swapped(version)
    }

    fn catch_up(&self, setup: &Path, version: &str, reopen: Reopen) -> Result<(), UpdateError> {
        self.inner.catch_up(setup, version, reopen)
    }

    /// The folders as places in the data folder: its own path is this PC's.
    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        let inside = |path: &Path| {
            let place = path.strip_prefix(self.folder()).unwrap_or(path);
            place.to_string_lossy().replace('\\', "/")
        };
        let asked =
            json!({"from": old_version, "prepared": inside(prepared), "target": inside(target)});
        self.note(asked).start(prepared, target, old_version)
    }
}
