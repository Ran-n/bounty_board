/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:28.737016
+ Revised: 	2026/12/21 21:34:46.123846
*/

//! The three alert channels the app wires (`composition/real/people.rs`), each on a stand-in that writes down what it
//! was given: Windows' toasts on a shower that keeps the XML, e-mail on a mail server that keeps the letter, and
//! Telegram over HTTP on a local Bot API. The dispatcher is the app's, on the model's in-memory
//! store: what is under test is the way out, not the notification log (the database's own tests hold that).

use bounty_board_alerts::testing::AlertsState;
use bounty_board_alerts::{Alert, DispatchSetup, Dispatcher, Notifier};
use bounty_board_core::testing::{FakeClock, start};
use bounty_board_events::testing::MemoryUow;
use bounty_board_http::testing::{Reply, Seen, Server, direct};
use bounty_board_notify::email::{Letter, Login, MailServer, Server as SmtpServer, SmtpFailure};
use bounty_board_notify::{
    EmailNotifier, PhotoSource, TelegramNotifier, ToastNotifier, ToastShower,
};
use bounty_board_settings::ports::{SMTP_PASSWORD, TELEGRAM_TOKEN};
use bounty_board_settings::testing::{FakeSettings, FakeVault};
use bounty_board_settings::{EmailSettings, SecretVault, Settings, TelegramSettings};
use std::sync::{Arc, Mutex, PoisonError};

const TOKEN: &str = "123:abc";
/// What the stand-in for saved pictures hands Telegram: not a real JPEG, which the Bot API stand-in never decodes.
pub const PHOTO: &[u8] = b"a photo of the product";

/// Windows' toasts, as the XML each one would show.
#[derive(Default)]
pub struct Shown(Mutex<Vec<String>>);

impl ToastShower for Shown {
    fn show(&self, xml: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(xml.to_owned());
        Ok(())
    }
}

/// The mail server, as the letters it was handed.
#[derive(Default)]
pub struct Mailed(Mutex<Vec<Vec<u8>>>);

impl MailServer for Mailed {
    fn deliver(
        &self,
        _: &SmtpServer<'_>,
        _: &Login<'_>,
        letter: &Letter<'_>,
    ) -> Result<(), SmtpFailure> {
        let mut letters = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        letters.push(letter.bytes.to_vec());
        Ok(())
    }
}

/// The product pictures Telegram sends, as their saved copies would give them.
struct Photos;

impl PhotoSource for Photos {
    fn jpeg(&self, _url: &str) -> Result<Vec<u8>, bounty_board_alerts::NotifyError> {
        Ok(PHOTO.to_vec())
    }
}

/// Every channel switched on, with its password or token saved, and what each was handed.
pub struct World {
    pub shown: Arc<Shown>,
    pub mailed: Arc<Mailed>,
    pub bot: Server,
    dispatcher: Dispatcher<MemoryUow<AlertsState>>,
}

impl World {
    pub fn new() -> Self {
        let vault = Arc::new(FakeVault::default());
        vault.set(SMTP_PASSWORD, "app password").expect("saved");
        vault.set(TELEGRAM_TOKEN, TOKEN).expect("saved");
        let vault: Arc<dyn SecretVault> = vault;
        let bot = Server::start(|_| Reply::json(200, r#"{"ok": true, "result": {}}"#));
        let (shown, mailed) = (Arc::new(Shown::default()), Arc::new(Mailed::default()));
        let telegram = TelegramNotifier::new(vault.clone(), direct())
            .with_api(&bot.origin())
            .with_photos(Arc::new(Photos));
        let notifiers: Vec<Arc<dyn Notifier>> = vec![
            Arc::new(ToastNotifier::new(shown.clone())),
            Arc::new(EmailNotifier::new(vault, mailed.clone())),
            Arc::new(telegram),
        ];
        let setup = DispatchSetup {
            notifiers,
            settings: Arc::new(FakeSettings::new(every_channel_on())),
            clock: Arc::new(FakeClock::new(start())),
            fallback_link: "https://site.test/events/".to_owned(),
        };
        let dispatcher = Dispatcher::new(MemoryUow::new(AlertsState::default()), setup);
        Self {
            shown,
            mailed,
            bot,
            dispatcher,
        }
    }

    /// Send `alert` the way a check does, and check every channel took it.
    pub fn send(&self, alert: Alert) {
        let result = self
            .dispatcher
            .dispatch(vec![alert])
            .expect("the alert logged");
        assert!(result.failures().is_empty(), "{:?}", result.failures());
    }

    pub fn toasts(&self) -> Vec<String> {
        self.shown
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn letters(&self) -> Vec<Vec<u8>> {
        self.mailed
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The Bot API's calls of `method`.
    pub fn telegram(&self, method: &str) -> Vec<Seen> {
        self.bot.calls(method)
    }
}

fn every_channel_on() -> Settings {
    let defaults = Settings::default();
    Settings {
        toast_enabled: true,
        email: EmailSettings {
            enabled: true,
            sender: "me@mail.test".to_owned(),
            recipient: "you@mail.test".to_owned(),
            ..defaults.email
        },
        telegram: TelegramSettings {
            enabled: true,
            chat_id: "42".to_owned(),
        },
        ..Settings::default()
    }
}
