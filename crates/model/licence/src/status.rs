/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:42.153988
+ Revised: 	2026/12/15 15:10:42.153988
*/

//! What the app may do with its licence ([`LicenceStatus`]), and the server's definitive answers ([`Refusal`]).

use jiff::Timestamp;
use std::{fmt, time::Duration};

/// Where the licence stands. Only [`LicenceKind::Licensed`] lets the app run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LicenceKind {
    Licensed,
    /// No licence on this computer yet: ask for a key.
    NeedsActivation,
    /// Malformed, unknown, or another product's key: ask again.
    InvalidKey,
    /// In use on another computer: say how to ask for a reset.
    AlreadyActivatedElsewhere,
    /// Revoked, or this computer was reset: locked; a new key can be entered.
    Revoked,
    Expired,
    ProductUnavailable,
    /// 30 days offline, or the clock was set back: ask to connect.
    NeedsCheck,
    RateLimited,
    /// Activating needs the licence server, which can't be reached.
    Unreachable,
}

impl LicenceKind {
    pub const ALL: [Self; 10] = [
        Self::Licensed,
        Self::NeedsActivation,
        Self::InvalidKey,
        Self::AlreadyActivatedElsewhere,
        Self::Revoked,
        Self::Expired,
        Self::ProductUnavailable,
        Self::NeedsCheck,
        Self::RateLimited,
        Self::Unreachable,
    ];

    /// The name the Python app gives it (`licensed`, `needs_activation`, …).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Licensed => "licensed",
            Self::NeedsActivation => "needs_activation",
            Self::InvalidKey => "invalid_key",
            Self::AlreadyActivatedElsewhere => "already_activated_elsewhere",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::ProductUnavailable => "product_unavailable",
            Self::NeedsCheck => "needs_check",
            Self::RateLimited => "rate_limited",
            Self::Unreachable => "unreachable",
        }
    }
}

impl fmt::Display for LicenceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What the app may do with its licence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceStatus {
    pub kind: LicenceKind,
    /// When a licence that isn't permanent ends (`Licensed`), or ended (`Expired`, when known).
    pub licence_expires_at: Option<Timestamp>,
    /// When the saved licence runs out without an online check (`Licensed`).
    pub offline_until: Option<Timestamp>,
    /// A test licence (`Licensed`): for trying the app on any number of computers, not a sale.
    pub test: bool,
    /// How long to wait (`RateLimited`).
    pub retry_after: Option<Duration>,
}

impl LicenceStatus {
    /// A status of `kind` and nothing more.
    pub fn of(kind: LicenceKind) -> Self {
        Self {
            kind,
            licence_expires_at: None,
            offline_until: None,
            test: false,
            retry_after: None,
        }
    }

    pub fn licensed(&self) -> bool {
        self.kind == LicenceKind::Licensed
    }
}

/// A definitive answer from the server, kept until a new activation succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    Revoked,
    Expired,
    ProductUnavailable,
}

impl Refusal {
    /// The name it is saved under.
    pub fn as_str(self) -> &'static str {
        self.kind().as_str()
    }

    /// The refusal saved as `name`, if it is one.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Revoked, Self::Expired, Self::ProductUnavailable]
            .into_iter()
            .find(|refusal| refusal.as_str() == name)
    }

    /// The status it locks the app in.
    pub fn kind(self) -> LicenceKind {
        match self {
            Self::Revoked => LicenceKind::Revoked,
            Self::Expired => LicenceKind::Expired,
            Self::ProductUnavailable => LicenceKind::ProductUnavailable,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
