/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.350969
+ Revised: 	2026/12/23 15:00:22.590862
*/

//! Email notifications over SMTP with implicit TLS (Gmail: port 465 and an app password), through the account in
//! settings; the password is in the credential store.

pub mod smtp;
pub mod unreachable;

pub use smtp::{Letter, LettreServer, Login, MailServer, Server, SmtpFailure};
pub use unreachable::Unreachable;

use bounty_board_alerts::{Batching, Message, Notifier, NotifyError, PersonalNotifier};
use bounty_board_settings::ports::SMTP_PASSWORD;
use bounty_board_settings::{SecretVault, Settings};
use lettre::message::header::{
    self, ContentType, Date, Header, HeaderName, HeaderValue, Headers, MIME_VERSION_1_0,
};
use lettre::message::{Body, Mailbox, Mailboxes};
use std::sync::Arc;

const TARGET: &str = "bounty_board::notify::email";

/// The email channel.
pub struct EmailNotifier {
    secrets: Arc<dyn SecretVault>,
    server: Arc<dyn MailServer>,
}

impl EmailNotifier {
    /// Mail through `server` (a [`LettreServer`] in the app).
    pub fn new(secrets: Arc<dyn SecretVault>, server: Arc<dyn MailServer>) -> Self {
        Self { secrets, server }
    }

    /// Mail through the real SMTP server named in settings.
    pub fn smtp(secrets: Arc<dyn SecretVault>) -> Self {
        Self::new(secrets, Arc::new(LettreServer::default()))
    }

    fn password(&self) -> Result<String, NotifyError> {
        let password = self.secrets.get(SMTP_PASSWORD).map_err(|error| {
            tracing::error!(target: TARGET, "reading the SMTP password failed: {error}");
            NotifyError(bounty_board_i18n::t("notify.email.unreadable"))
        })?;
        if password.is_empty() {
            return Err(NotifyError(bounty_board_i18n::t(
                "notify.email.no_password",
            )));
        }
        Ok(password)
    }
}

impl Notifier for EmailNotifier {
    fn channel(&self) -> &str {
        "email"
    }

    fn batching(&self) -> Batching {
        Batching::Together
    }

    fn is_enabled(&self, settings: &Settings) -> bool {
        let e = &settings.email;
        e.enabled && !e.sender.is_empty() && !e.recipient.is_empty() && !e.smtp_host.is_empty()
    }

    fn send(&self, message: &Message, settings: &Settings) -> Result<(), NotifyError> {
        self.send_to(&settings.email.recipient, message, settings)
    }
}

impl PersonalNotifier for EmailNotifier {
    /// Mails `address` from the SMTP account in settings.
    fn send_to(
        &self,
        address: &str,
        message: &Message,
        settings: &Settings,
    ) -> Result<(), NotifyError> {
        let e = &settings.email;
        if e.sender.is_empty() || e.smtp_host.is_empty() {
            return Err(NotifyError(bounty_board_i18n::t("notify.email.no_account")));
        }
        let password = self.password()?;
        let mail = build(message, &e.sender, address)?;
        let server = Server {
            host: &e.smtp_host,
            port: port(e.smtp_port)?,
            timeout: smtp::TIMEOUT,
        };
        let login = Login {
            user: &e.sender,
            password: &password,
        };
        let letter = Letter {
            from: &mail.from,
            to: &mail.to,
            bytes: &mail.bytes,
        };
        if let Err(failure) = self.server.deliver(&server, &login, &letter) {
            // never the server's own words: refusals quote the addresses, and logs go into diagnostics
            tracing::error!(target: TARGET, "email delivery failed: {failure}");
            return Err(NotifyError(bounty_board_i18n::t(failure.key())));
        }
        tracing::info!(target: TARGET, "email sent: {} alert(s)", message.headlines.len()); // never the address, nor a title: it can name a store
        Ok(())
    }

    fn main_address(&self, settings: &Settings) -> String {
        if self.is_enabled(settings) {
            settings.email.recipient.clone()
        } else {
            String::new()
        }
    }
}

/// The SMTP port in settings, which must be one (1 to 65535): any other number is logged and shown as the mail
/// server not reached, whose words point at the port.
fn port(setting: i64) -> Result<u16, NotifyError> {
    match u16::try_from(setting) {
        Ok(port) if port > 0 => Ok(port),
        _ => {
            tracing::error!(target: TARGET, "the SMTP port {setting} in settings is no port (1 to 65535)");
            Err(NotifyError(bounty_board_i18n::t(
                "notify.email.unreachable",
            )))
        }
    }
}

/// A message made into mail: its envelope's addresses and its bytes.
struct Mail {
    from: String,
    to: String,
    bytes: Vec<u8>,
}

/// The message as mail. The title can carry scraped text: its line breaks collapse to spaces (they would be header
/// injection). An address goes as written when it isn't one this side can read, and the server judges it (Python's
/// `EmailMessage`); only a line break in one fails the message.
fn build(message: &Message, sender: &str, address: &str) -> Result<Mail, NotifyError> {
    for (address, kind) in [(sender, "sender"), (address, "recipient")] {
        if address.contains(['\r', '\n']) {
            tracing::error!(target: TARGET, "email not built: a line break in the {kind}"); // never the address
            return Err(NotifyError(bounty_board_i18n::t(
                "notify.email.bad_message",
            )));
        }
    }
    let subject = bounty_board_core::text::single_spaced(&message.title);
    let body = if message.link.is_empty() {
        format!("{}\n", message.body)
    } else {
        format!("{}\n\n{}\n", message.body, message.link)
    };
    let body = Body::new(body);
    let mut headers = Headers::new();
    headers.set(Date::now());
    headers.insert_raw(HeaderValue::new(
        HeaderName::new_from_ascii_str("Subject"),
        subject,
    ));
    let from = address_header::<header::From>(&mut headers, sender);
    let to = address_header::<header::To>(&mut headers, address);
    headers.set(MIME_VERSION_1_0);
    headers.set(ContentType::TEXT_PLAIN);
    headers.set(body.encoding());
    let mut bytes = headers.to_string().into_bytes();
    bytes.extend_from_slice(b"\r\n");
    bytes.extend_from_slice(&body.into_vec());
    Ok(Mail { from, to, bytes })
}

/// Writes the address header `H` and gives the envelope's address: a mailbox's own address ("Me <me@x.test>" is
/// sent from me@x.test, as `smtplib` takes it from the header), or the address as written when it can't be read
/// as one, its line breaks already refused.
fn address_header<H: Header + From<Mailboxes>>(headers: &mut Headers, address: &str) -> String {
    if let Ok(mailbox) = address.parse::<Mailbox>() {
        let envelope = mailbox.email.to_string();
        headers.set(H::from(Mailboxes::from(mailbox)));
        return envelope;
    }
    let raw = address.to_owned();
    headers.insert_raw(HeaderValue::dangerous_new_pre_encoded(
        H::name(),
        raw.clone(),
        raw,
    ));
    let bracketed = address
        .rsplit_once('<')
        .and_then(|(_, rest)| rest.strip_suffix('>'));
    bracketed.unwrap_or(address).trim().to_owned()
}
