/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.272252
+ Revised: 	2026/12/23 15:00:22.961596
*/

//! The SMTP conversation, step by step so each refusal is told apart as Python's `smtplib` told them: the login
//! (a wrong password), the sender, the recipient, the message. [`LettreServer`] holds it over implicit TLS with
//! the system's certificate check (the server's certificate and name), as Python's default SSL context.

use super::unreachable::{self, Unreachable};
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{SmtpConnection, TlsParameters};
use lettre::transport::smtp::commands::Data;
use lettre::transport::smtp::extension::ClientId;
use std::fmt;
use std::net::Ipv4Addr;
use std::time::Duration;

const TARGET: &str = "bounty_board::notify::email";

/// How long connecting, and each step after it, may take.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// The mail server to connect to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Server<'a> {
    pub host: &'a str,
    pub port: u16,
    /// How long connecting, and each step after it, may take ([`TIMEOUT`] in the app).
    pub timeout: Duration,
}

/// The account to log in with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Login<'a> {
    pub user: &'a str,
    pub password: &'a str,
}

impl fmt::Debug for Login<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Login").finish_non_exhaustive()
    }
}

/// One mail: its envelope's addresses as written in settings (the server judges them) and its bytes.
#[derive(Debug, Clone, Copy)]
pub struct Letter<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub bytes: &'a [u8],
}

/// Why a mail didn't go, as `smtplib` named it, with the server's reply code when it gave one (never its words:
/// they quote the addresses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpFailure {
    /// The server couldn't be reached, or the secure connection to it failed: why.
    Connect(Unreachable),
    /// The connection broke during the conversation.
    Disconnected,
    /// The server didn't answer in time.
    Timeout,
    /// The login was refused.
    Authentication(Option<u16>),
    /// The sender was refused.
    SenderRefused(Option<u16>),
    /// The recipient was refused.
    RecipientRefused(Option<u16>),
    /// The message was refused.
    DataRefused(Option<u16>),
    /// Any other refusal (no login method in common).
    Refused(Option<u16>),
}

impl SmtpFailure {
    /// The `notify.*` key of the words shown.
    pub fn key(self) -> &'static str {
        match self {
            Self::Authentication(_) => "notify.email.auth",
            Self::SenderRefused(_) | Self::RecipientRefused(_) => "notify.email.address",
            Self::Connect(_) | Self::Disconnected | Self::Timeout => "notify.email.unreachable",
            Self::DataRefused(_) | Self::Refused(_) => "notify.email.refused",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Connect(_) => "SmtpConnectError", // shown with why: see Display
            Self::Disconnected => "SmtpServerDisconnected",
            Self::Timeout => "TimeoutError",
            Self::Authentication(_) => "SmtpAuthenticationError",
            Self::SenderRefused(_) => "SmtpSenderRefused",
            Self::RecipientRefused(_) => "SmtpRecipientsRefused",
            Self::DataRefused(_) => "SmtpDataError",
            Self::Refused(_) => "SmtpException",
        }
    }

    fn code(self) -> Option<u16> {
        match self {
            Self::Authentication(code)
            | Self::SenderRefused(code)
            | Self::RecipientRefused(code)
            | Self::DataRefused(code)
            | Self::Refused(code) => code,
            Self::Connect(_) | Self::Disconnected | Self::Timeout => None,
        }
    }
}

impl fmt::Display for SmtpFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Connect(why) = self {
            return write!(f, "{why}");
        }
        match self.code() {
            Some(code) => write!(f, "{} {code}", self.name()),
            None => f.write_str(self.name()),
        }
    }
}

/// Delivers mail: connects, logs in, sends and says goodbye.
pub trait MailServer: Send + Sync {
    fn deliver(
        &self,
        server: &Server<'_>,
        login: &Login<'_>,
        letter: &Letter<'_>,
    ) -> Result<(), SmtpFailure>;
}

/// Where the server's certificate is checked against.
#[derive(Clone)]
enum Trust {
    /// The system's certificate check.
    System,
    /// Only this root (the tests' own mail server).
    #[cfg(test)]
    Only(lettre::transport::smtp::client::Certificate),
}

/// SMTP over implicit TLS through `lettre`.
#[derive(Clone)]
pub struct LettreServer {
    trust: Trust,
}

impl Default for LettreServer {
    fn default() -> Self {
        Self {
            trust: Trust::System,
        }
    }
}

/// A step of the conversation, which names what its refusal was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Connect,
    Login,
    Sender,
    Recipient,
    Message,
}

impl LettreServer {
    /// A server checked against `root` alone, for the tests' mail server.
    #[cfg(test)]
    pub(crate) fn trusting(root: lettre::transport::smtp::client::Certificate) -> Self {
        Self {
            trust: Trust::Only(root),
        }
    }

    /// Whether the server's certificate is checked by the system (Python's `ssl.create_default_context()`).
    #[cfg(test)]
    pub(crate) fn checks_with_the_system(&self) -> bool {
        matches!(self.trust, Trust::System)
    }

    fn tls(&self, host: &str) -> Result<TlsParameters, lettre::transport::smtp::Error> {
        match &self.trust {
            Trust::System => TlsParameters::new_rustls(host.to_owned()),
            #[cfg(test)]
            Trust::Only(root) => TlsParameters::builder(host.to_owned())
                .certificate_store(lettre::transport::smtp::client::CertificateStore::None)
                .add_root_certificate(root.clone())
                .build_rustls(),
        }
    }

    fn connect(&self, server: &Server<'_>) -> Result<SmtpConnection, SmtpFailure> {
        let addresses =
            unreachable::addresses(server.host, server.port).map_err(SmtpFailure::Connect)?;
        let tls = self
            .tls(server.host)
            .map_err(|e| failure(Step::Connect, &e))?;
        // The computer's own name is nobody's business: the address of "here", as mail programs behind a router send.
        let hello = ClientId::Ipv4(Ipv4Addr::LOCALHOST);
        SmtpConnection::connect(
            addresses.as_slice(),
            Some(server.timeout),
            &hello,
            Some(&tls),
            None,
        )
        .map_err(|e| failure(Step::Connect, &e))
    }
}

impl MailServer for LettreServer {
    fn deliver(
        &self,
        server: &Server<'_>,
        login: &Login<'_>,
        letter: &Letter<'_>,
    ) -> Result<(), SmtpFailure> {
        let mut connection = self.connect(server)?;
        let credentials = Credentials::new(login.user.to_owned(), login.password.to_owned());
        let mechanisms = [Mechanism::Plain, Mechanism::Login];
        connection
            .auth(&mechanisms, &credentials)
            .map_err(|e| failure(Step::Login, &e))?;
        send(&mut connection, letter)?;
        if let Err(error) = connection.quit() {
            // the mail went: a goodbye that failed changes nothing
            tracing::warn!(target: TARGET, "saying goodbye to the mail server failed: {}", failure(Step::Message, &error));
        }
        Ok(())
    }
}

/// The envelope and the message. The addresses go as written: the server refuses one it can't take, as it did
/// Python's; a line break in one, which would be a second command, is refused before it is sent.
fn send(connection: &mut SmtpConnection, letter: &Letter<'_>) -> Result<(), SmtpFailure> {
    let step = |step: Step| move |e: lettre::transport::smtp::Error| failure(step, &e);
    let commands = [
        (Step::Sender, "MAIL FROM", letter.from),
        (Step::Recipient, "RCPT TO", letter.to),
    ];
    for (at, verb, address) in commands {
        if address.contains(['\r', '\n']) {
            tracing::error!(target: TARGET, "a line break in the address of {verb}"); // never the address
            return Err(refused(at));
        }
        connection
            .command(format!("{verb}:<{address}>\r\n"))
            .map_err(step(at))?;
    }
    connection.command(Data).map_err(step(Step::Message))?;
    connection
        .message(letter.bytes)
        .map_err(step(Step::Message))?;
    Ok(())
}

/// The refusal of a step the server never saw.
fn refused(step: Step) -> SmtpFailure {
    match step {
        Step::Sender => SmtpFailure::SenderRefused(None),
        _ => SmtpFailure::RecipientRefused(None),
    }
}

/// What a failed step means.
fn failure(step: Step, error: &lettre::transport::smtp::Error) -> SmtpFailure {
    if error.is_timeout() {
        return SmtpFailure::Timeout;
    }
    let code = error
        .status()
        .and_then(|code| code.to_string().parse().ok());
    if step == Step::Connect {
        return SmtpFailure::Connect(Unreachable::of(error, code));
    }
    if code.is_none() && !error.is_client() {
        return SmtpFailure::Disconnected;
    }
    match step {
        Step::Login if error.is_client() => SmtpFailure::Refused(code),
        Step::Login => SmtpFailure::Authentication(code),
        Step::Sender => SmtpFailure::SenderRefused(code),
        Step::Recipient => SmtpFailure::RecipientRefused(code),
        Step::Message | Step::Connect => SmtpFailure::DataRefused(code),
    }
}
