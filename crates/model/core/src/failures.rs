/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:59.853030
+ Revised: 	2026/12/15 13:30:39.852263
*/

//! The kinds of failure reading a source ends in, and what to tell the user about each, in the language in use.
//! An error's own text is for the log (URLs, HTTP internals, type names, always in English); the user reads what
//! kind of failure it was and what to do:
//!
//! - refused ([`SourceError::Refused`]): the source's reason, already in words;
//! - signed out ([`SourceError::SignedOut`]): the sign-in is no longer accepted;
//! - gone ([`SourceError::Missing`], HTTP 404): removed from the source;
//! - a layout the app doesn't understand ([`SourceError::Layout`]): the site may have changed;
//! - unreachable ([`SourceError::Unreachable`]): the source couldn't be reached;
//! - the OS credential store failing ([`SecretVaultError`]);
//! - anything else is a bug in the app: the details are in the log.
//!
//! [`os_failure_text`] does the same for Windows refusing a file or folder: no permission, not there, the disk
//! full, or anything else.

use bounty_board_i18n::Translator;
use std::{error::Error, fmt, io, sync::Arc};

/// A source's own reason for turning a request down, worded for the user when it is shown (so in the language
/// in use then). Its `Display` is the detail for the log; the default reason is that same text.
pub trait Refusal: fmt::Display + fmt::Debug + Send + Sync {
    fn reason(&self, _translator: &Translator) -> String {
        self.to_string()
    }
}

/// A refusal that is its own reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Refusal for Refused {}

/// A source (the official site, TCG+, the release feed…) could not give what was asked for. Each kind carries
/// the detail for the log.
#[derive(Debug, Clone, thiserror::Error)]
pub enum SourceError {
    /// The source could not be read.
    #[error("{0}")]
    Unreachable(String),
    /// The source was read but yielded nothing: its layout probably changed.
    #[error("{0}")]
    Layout(String),
    /// The source no longer has what was asked for (HTTP 404): removed, or moved.
    #[error("{0}")]
    Missing(String),
    /// The source answered and turned the request down; [`Refusal::reason`] says why, in words for the user.
    #[error("{0}")]
    Refused(Arc<dyn Refusal>),
    /// TCG+ no longer accepts the session token (expired, signed out elsewhere, or never valid).
    #[error("{0}")]
    SignedOut(String),
}

impl SourceError {
    /// A refusal whose reason is `message` itself.
    pub fn refused(message: impl Into<String>) -> Self {
        Self::Refused(Arc::new(Refused(message.into())))
    }
}

/// The OS credential store refused a read or write.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SecretVaultError(pub String);

/// The source a failure came from, as the user knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    TcgPlus,
    OfficialSite,
    /// Where new versions of the app are published (GitHub).
    Releases,
}

impl Source {
    pub const ALL: [Self; 3] = [Self::TcgPlus, Self::OfficialSite, Self::Releases];

    /// The key under `failure.source` naming it.
    pub fn key(self) -> &'static str {
        match self {
            Self::TcgPlus => "tcg_plus",
            Self::OfficialSite => "official_site",
            Self::Releases => "releases",
        }
    }
}

/// The failure in words for the user, in the language in use (see the module's documentation); never the
/// error's own text. Only the error itself is looked at, as Python's `isinstance` did: an error of another type
/// that wraps a [`SourceError`] reads as a bug, so a source hands its [`SourceError`] over as it is.
pub fn failure_text(error: &(dyn Error + 'static), source: Source) -> String {
    failure_text_in(bounty_board_i18n::shared(), error, source)
}

/// [`failure_text`] in `translator`'s language.
pub fn failure_text_in(
    translator: &Translator,
    error: &(dyn Error + 'static),
    source: Source,
) -> String {
    let name = translator.t(&format!("failure.source.{}", source.key()), &[]);
    let with_name = |key: &str| translator.t(key, &[("source", &name)]);
    let text = match error.downcast_ref::<SourceError>() {
        Some(SourceError::Refused(refusal)) => refusal.reason(translator),
        Some(SourceError::SignedOut(_)) => with_name("failure.signed_out"),
        Some(SourceError::Missing(_)) => with_name("failure.missing"),
        Some(SourceError::Layout(_)) => with_name("failure.layout"),
        Some(SourceError::Unreachable(_)) => with_name("failure.unreachable"),
        None => unexpected_failure_text_in(translator, error),
    };
    capitalised(&text) // the source's name may open the sentence: "the One Piece site …"
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A failure no source explains, in words: the credential store failing, else a bug (details in the log).
pub fn unexpected_failure_text(error: &(dyn Error + 'static)) -> String {
    unexpected_failure_text_in(bounty_board_i18n::shared(), error)
}

/// [`unexpected_failure_text`] in `translator`'s language.
pub fn unexpected_failure_text_in(
    translator: &Translator,
    error: &(dyn Error + 'static),
) -> String {
    let key = if error.is::<SecretVaultError>() {
        "failure.vault"
    } else {
        "failure.bug"
    };
    translator.t(key, &[])
}

/// Windows codes Python reads as `PermissionError` (`EACCES`): access denied, a sharing or lock violation, a
/// write-protected or locked drive, and the rest of its list.
const DENIED: [i32; 28] = [
    5, 16, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 65, 82, 83, 108,
    132, 158, 167, 10013,
];
/// Windows codes Python reads as `FileNotFoundError` (`ENOENT`).
const NOT_FOUND: [i32; 8] = [2, 3, 15, 18, 53, 67, 161, 206];
/// `ERROR_HANDLE_DISK_FULL`, `ERROR_DISK_FULL`.
pub const DISK_FULL_WINDOWS: [i32; 2] = [39, 112];

/// The system an error's raw code comes from: Windows codes mean something only on Windows (elsewhere the same
/// number is an `errno`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Os {
    Windows,
    Other,
}

impl Os {
    /// The system this runs on.
    pub(crate) const HOST: Self = if cfg!(windows) {
        Self::Windows
    } else {
        Self::Other
    };
}

/// Whether Python would raise this as `PermissionError`: no permission, or (on Windows) the file is busy.
pub fn is_permission_error(error: &io::Error) -> bool {
    is_permission_error_on(error, Os::HOST)
}

/// Whether Python would raise this as `FileNotFoundError`.
pub fn is_not_found_error(error: &io::Error) -> bool {
    is_not_found_error_on(error, Os::HOST)
}

/// Whether the disk is full.
pub fn is_disk_full_error(error: &io::Error) -> bool {
    is_disk_full_error_on(error, Os::HOST)
}

fn is_permission_error_on(error: &io::Error, os: Os) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied || windows_code_in(error, &DENIED, os)
}

fn is_not_found_error_on(error: &io::Error, os: Os) -> bool {
    error.kind() == io::ErrorKind::NotFound || windows_code_in(error, &NOT_FOUND, os)
}

fn is_disk_full_error_on(error: &io::Error, os: Os) -> bool {
    error.kind() == io::ErrorKind::StorageFull || windows_code_in(error, &DISK_FULL_WINDOWS, os)
}

fn windows_code_in(error: &io::Error, codes: &[i32], os: Os) -> bool {
    os == Os::Windows
        && error
            .raw_os_error()
            .is_some_and(|code| codes.contains(&code))
}

/// Windows refusing a file or folder, in words for the user; never the error's own text.
pub fn os_failure_text(error: &io::Error) -> String {
    os_failure_text_in(bounty_board_i18n::shared(), error)
}

/// [`os_failure_text`] in `translator`'s language.
pub fn os_failure_text_in(translator: &Translator, error: &io::Error) -> String {
    translator.t(os_failure_key(error, Os::HOST), &[])
}

/// The words for `error` as raised on `os`: its kind, or the Windows code it carries there.
pub(crate) fn os_failure_key(error: &io::Error, os: Os) -> &'static str {
    if is_permission_error_on(error, os) {
        "failure.os.denied"
    } else if is_not_found_error_on(error, os) {
        "failure.os.not_found"
    } else if is_disk_full_error_on(error, os) {
        "failure.os.disk_full"
    } else {
        "failure.os.other"
    }
}
