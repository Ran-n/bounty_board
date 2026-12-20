/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.041241
+ Revised: 	2026/12/20 01:11:43.811233
*/

//! `test_notifiers.py`'s email cases on a recording mail server: what is sent, with which account, and the
//! failures before anything is sent.

use super::{email_settings, locked_vault, message, msg, telegram_settings, vault_with};
use crate::email::{
    EmailNotifier, Letter, LettreServer, Login, MailServer, Server, SmtpFailure, Unreachable, smtp,
};
use crate::telegram::TelegramNotifier;
use bounty_board_alerts::{Notifier, NotifyError, PersonalNotifier};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::Settings;
use bounty_board_settings::ports::SMTP_PASSWORD;
use bounty_board_settings::testing::FakeVault;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One delivery as the recording server got it.
#[derive(Debug, Clone)]
pub(super) struct Delivered {
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) timeout: Duration,
    pub(super) login: (String, String),
    pub(super) from: String,
    pub(super) to: String,
    pub(super) mail: String,
}

impl Delivered {
    /// A header's value, as written.
    pub(super) fn header(&self, name: &str) -> String {
        let prefix = format!("{name}: ");
        let line = self
            .mail
            .lines()
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_default();
        line.trim_start_matches(&prefix).to_owned()
    }
}

/// Records every delivery, or fails each with `fail` (Python's `MagicMock` SMTP factory).
#[derive(Default)]
pub(super) struct Recorder {
    pub(super) delivered: Mutex<Vec<Delivered>>,
    pub(super) fail: Option<SmtpFailure>,
}

impl MailServer for Recorder {
    fn deliver(
        &self,
        server: &Server<'_>,
        login: &Login<'_>,
        letter: &Letter<'_>,
    ) -> Result<(), SmtpFailure> {
        self.delivered.lock().unwrap().push(Delivered {
            host: server.host.to_owned(),
            port: server.port,
            timeout: server.timeout,
            login: (login.user.to_owned(), login.password.to_owned()),
            from: letter.from.to_owned(),
            to: letter.to.to_owned(),
            mail: String::from_utf8_lossy(letter.bytes).into_owned(),
        });
        self.fail.map_or(Ok(()), Err)
    }
}

fn with_password(password: &str) -> Arc<FakeVault> {
    vault_with(SMTP_PASSWORD, password)
}

fn delivered(recorder: &Recorder) -> Vec<Delivered> {
    recorder.delivered.lock().unwrap().clone()
}

#[test]
fn test_email_sends_with_saved_password() {
    let recorder = Arc::new(Recorder::default());
    EmailNotifier::new(with_password("app-pass"), recorder.clone())
        .send(&msg(), &email_settings())
        .unwrap();
    let [sent] = delivered(&recorder).try_into().unwrap();
    assert_eq!(
        (sent.host.as_str(), sent.port, sent.timeout),
        ("smtp.gmail.com", 465, Duration::from_secs(30))
    );
    assert_eq!(smtp::TIMEOUT, Duration::from_secs(30));
    // the TLS context: the app's server checks the certificate and name against the system's
    assert!(LettreServer::default().checks_with_the_system());
    assert_eq!(sent.login, ("me@x.test".to_owned(), "app-pass".to_owned()));
    assert_eq!(
        (sent.header("Subject"), sent.header("To")),
        (msg().title, "you@x.test".to_owned())
    );
    assert!(
        sent.mail.contains("full body") && sent.mail.contains("https://x.test/?a=1&b=2"),
        "{}",
        sent.mail
    );
}

#[test]
fn regression_email_log_leaves_the_addresses_out() {
    // The recipient used to be logged, and logs go whole into Save diagnostics.
    let notifier = EmailNotifier::new(with_password("app-pass"), Arc::new(Recorder::default()));
    let (sent, logged) = logs_at(tracing::Level::TRACE, || {
        notifier.send(&msg(), &email_settings())
    });
    sent.unwrap();
    assert!(
        logged.contains("email sent") && !logged.contains("x.test"),
        "{logged}"
    );
}

#[test]
fn test_email_without_password_fails_clearly() {
    let notifier = EmailNotifier::new(
        Arc::new(FakeVault::default()),
        Arc::new(Recorder::default()),
    );
    let NotifyError(shown) = notifier.send(&msg(), &email_settings()).unwrap_err();
    assert!(shown.contains("no SMTP password"), "{shown}");
}

#[test]
fn test_email_vault_failure_is_notify_error() {
    let notifier = EmailNotifier::new(locked_vault(), Arc::new(Recorder::default()));
    let (sent, logged) = logs_at(tracing::Level::ERROR, || {
        notifier.send(&msg(), &email_settings())
    });
    let NotifyError(shown) = sent.unwrap_err();
    assert!(
        shown.contains("couldn't be read from Windows Credential Manager"),
        "{shown}"
    );
    assert!(logged.contains("locked"), "{logged}");
}

#[test]
fn test_email_to_a_player_uses_the_account_in_settings() {
    let recorder = Arc::new(Recorder::default());
    let mut settings = email_settings();
    settings.email.enabled = false; // the main channel is off: players still get mail
    settings.email.recipient = String::new();
    EmailNotifier::new(with_password("app-pass"), recorder.clone())
        .send_to("ana@x.test", &msg(), &settings)
        .unwrap();
    let [sent] = delivered(&recorder).try_into().unwrap();
    assert_eq!(sent.login, ("me@x.test".to_owned(), "app-pass".to_owned()));
    assert_eq!(
        (sent.to.as_str(), sent.header("To")),
        ("ana@x.test", "ana@x.test".to_owned())
    );
}

#[test]
fn test_email_to_a_player_without_an_account_fails_clearly() {
    let notifier = EmailNotifier::new(
        Arc::new(FakeVault::default()),
        Arc::new(Recorder::default()),
    );
    let NotifyError(shown) = notifier
        .send_to("ana@x.test", &msg(), &Settings::default())
        .unwrap_err();
    assert!(shown.contains("no email account"), "{shown}");
}

#[test]
fn test_main_addresses_only_while_the_channel_is_on() {
    let email = EmailNotifier::smtp(Arc::new(FakeVault::default()));
    let telegram = TelegramNotifier::new(
        Arc::new(FakeVault::default()),
        bounty_board_http::testing::direct(),
    );
    let (mut on_email, mut on_telegram) = (email_settings(), telegram_settings());
    assert_eq!(
        (
            email.main_address(&on_email),
            telegram.main_address(&on_telegram)
        ),
        ("you@x.test".into(), "42".into())
    );
    on_email.email.enabled = false;
    on_telegram.telegram.enabled = false;
    assert_eq!(
        (
            email.main_address(&on_email),
            telegram.main_address(&on_telegram)
        ),
        (String::new(), String::new())
    );
}

#[test]
fn test_email_enabled_needs_addresses() {
    let email = EmailNotifier::smtp(Arc::new(FakeVault::default()));
    let mut s = email_settings();
    assert!(email.is_enabled(&s));
    s.email.recipient = String::new();
    assert!(!email.is_enabled(&s));
    assert_eq!(email.channel(), "email");
}

#[test]
fn regression_a_line_break_in_the_subject_collapses_to_a_space() {
    // A line break in the headline (scraped text) used to make EmailMessage raise a bare ValueError.
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    notifier
        .send(
            &message("Bounty\r\nBoard:  2\nupdates", &[], "body", ""),
            &email_settings(),
        )
        .unwrap();
    assert_eq!(
        delivered(&recorder)[0].header("Subject"),
        "Bounty Board: 2 updates"
    );
}

#[test]
fn regression_the_subject_collapses_python_whitespace() {
    // Python's str.split() also splits on the information separators U+001C-U+001F, which Rust's own
    // split_whitespace keeps: a scraped title carrying one must get the same Subject as in Python.
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    notifier
        .send(
            &message(
                "Bounty\u{1c}Board:\u{1d}2\u{1e}\u{1f}new\u{b}\u{c}updates",
                &[],
                "body",
                "",
            ),
            &email_settings(),
        )
        .unwrap();
    assert_eq!(
        delivered(&recorder)[0].header("Subject"),
        "Bounty Board: 2 new updates"
    );
}

#[test]
fn regression_a_line_break_in_the_recipient_is_a_notify_error() {
    // A line break in an address used to escape as a ValueError instead of a NotifyError.
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    let (sent, logged) = logs_at(tracing::Level::TRACE, || {
        notifier.send_to("ana@x.test\r\nBcc: z@x.test", &msg(), &email_settings())
    });
    let NotifyError(shown) = sent.unwrap_err();
    assert!(shown.contains("message couldn't be built"), "{shown}");
    assert!(delivered(&recorder).is_empty());
    assert!(!logged.contains("ana@x.test"), "{logged}");
}

#[test]
fn unit_a_sender_that_is_no_address_is_a_notify_error() {
    let notifier = EmailNotifier::new(with_password("x"), Arc::new(Recorder::default()));
    let mut settings = email_settings();
    settings.email.sender = "me\r\n@x.test".to_owned();
    let NotifyError(shown) = notifier.send(&msg(), &settings).unwrap_err();
    assert!(shown.contains("message couldn't be built"), "{shown}");
}

#[test]
fn regression_an_address_the_players_tab_saves_goes_to_the_server_as_written() {
    // lettre's own parser refused "a.b@c..d" (an empty label), which the Players tab accepts: the mail failed as
    // "couldn't be built" instead of reaching the server, which judges the address (Python's EmailMessage).
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    let cases = [
        ("a.b@c..d", "a.b@c..d", "a.b@c..d"),
        ("ü@é.ç", "ü@é.ç", "ü@é.ç"),
        ("no-at-sign", "no-at-sign", "no-at-sign"),
        ("Ana <ana@x.test>", "ana@x.test", "Ana <ana@x.test>"),
        ("Ana <a.b@c..d>", "a.b@c..d", "Ana <a.b@c..d>"),
    ];
    for (address, _, _) in cases {
        notifier
            .send_to(address, &msg(), &email_settings())
            .unwrap();
    }
    let sent: Vec<(String, String)> = delivered(&recorder)
        .iter()
        .map(|d| (d.to.clone(), d.header("To")))
        .collect();
    let expected: Vec<(String, String)> = cases
        .iter()
        .map(|(_, envelope, header)| ((*envelope).to_owned(), (*header).to_owned()))
        .collect();
    assert_eq!(sent, expected);
}

#[test]
fn unit_a_sender_with_a_name_is_sent_from_its_address() {
    // smtplib took the envelope from the From header's address, so a name in settings still sent.
    let recorder = Arc::new(Recorder::default());
    let mut settings = email_settings();
    settings.email.sender = "Bounty Board <me@x.test>".to_owned();
    EmailNotifier::new(with_password("x"), recorder.clone())
        .send(&msg(), &settings)
        .unwrap();
    let [sent] = delivered(&recorder).try_into().unwrap();
    assert_eq!(sent.from, "me@x.test");
    // the same mailbox as Python's header, its name quoted (RFC 5322 allows both)
    assert_eq!(sent.header("From"), "\"Bounty Board\" <me@x.test>");
}

#[test]
fn regression_an_smtp_port_that_is_no_port_is_named_in_the_log() {
    // An out-of-range port became port 0 with no word: a generic "couldn't reach" hid the bad setting.
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    for port in [0, -1, 65_536, i64::MAX] {
        let mut settings = email_settings();
        settings.email.smtp_port = port;
        let (sent, logged) = logs_at(tracing::Level::ERROR, || notifier.send(&msg(), &settings));
        let NotifyError(shown) = sent.unwrap_err();
        assert_eq!(shown, bounty_board_i18n::t("notify.email.unreachable"));
        assert!(
            logged.contains(&format!("the SMTP port {port} in settings is no port")),
            "{logged}"
        );
    }
    assert!(delivered(&recorder).is_empty());
    let mut settings = email_settings();
    settings.email.smtp_port = 65_535;
    notifier.send(&msg(), &settings).unwrap();
    assert_eq!(delivered(&recorder)[0].port, 65_535);
}

#[test]
fn unit_a_message_without_a_link_ends_with_its_body() {
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    notifier
        .send(&message("t", &[], "only the body", ""), &email_settings())
        .unwrap();
    assert!(
        delivered(&recorder)[0]
            .mail
            .trim_end()
            .ends_with("only the body")
    );
}

/// What sending `MSG` through a server failing with `failure` shows and logs.
fn failed_with(failure: SmtpFailure) -> (String, String) {
    let recorder = Arc::new(Recorder {
        fail: Some(failure),
        ..Recorder::default()
    });
    let notifier = EmailNotifier::new(with_password("x"), recorder);
    let (sent, logged) = logs_at(tracing::Level::ERROR, || {
        notifier.send(&msg(), &email_settings())
    });
    (sent.unwrap_err().0, logged)
}

#[test]
fn test_email_failures_say_what_went_wrong() {
    let cases = [
        (
            SmtpFailure::RecipientRefused(Some(550)),
            "refused an email address",
        ),
        (
            SmtpFailure::SenderRefused(Some(550)),
            "refused an email address",
        ),
        (
            SmtpFailure::Connect(Unreachable::Greeting(421)),
            "Couldn't reach the mail server",
        ),
        (SmtpFailure::Disconnected, "Couldn't reach the mail server"),
        (SmtpFailure::Timeout, "Couldn't reach the mail server"),
        (
            SmtpFailure::DataRefused(Some(554)),
            "The mail server refused the message",
        ),
        (
            SmtpFailure::Authentication(Some(535)),
            "didn't accept the address and password",
        ),
        (
            SmtpFailure::Refused(None),
            "The mail server refused the message",
        ),
    ];
    for (failure, text) in cases {
        let (shown, logged) = failed_with(failure);
        assert!(shown.contains(text), "{failure:?}: {shown}");
        assert!(
            logged.contains(&failure.to_string()),
            "{failure:?}: {logged}"
        );
    }
}

#[test]
fn unit_a_login_never_shows_its_password() {
    let login = Login {
        user: "me@x.test",
        password: "app-pass",
    };
    let shown = format!("{login:?}");
    assert!(
        !shown.contains("app-pass") && !shown.contains("me@x.test"),
        "{shown}"
    );
}

#[test]
fn unit_a_body_beyond_ascii_is_plain_utf_8_text() {
    let recorder = Arc::new(Recorder::default());
    let notifier = EmailNotifier::new(with_password("x"), recorder.clone());
    let body = "Date: Nov 1 → Nov 8, Elx, España, 東京";
    notifier
        .send(&message("Cambió", &[], body, ""), &email_settings())
        .unwrap();
    let sent = &delivered(&recorder)[0];
    assert_eq!(sent.header("MIME-Version"), "1.0");
    assert_eq!(sent.header("Content-Type"), "text/plain; charset=utf-8");
    assert!(
        !sent.header("Content-Transfer-Encoding").is_empty(),
        "{}",
        sent.mail
    );
}
