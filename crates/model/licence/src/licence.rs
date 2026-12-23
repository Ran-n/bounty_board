/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.739890
+ Revised: 	2026/12/23 15:00:19.226701
*/

//! The app's licence from Clavren: activating a key on this computer, running offline on the saved licence for up
//! to 30 days, and checking it online once a day. The same behaviour as the Rust `clavren-client` crate and the
//! Python app:
//!
//! - [`Licence::status`] answers from the saved state without going online or touching the disk, fast enough for
//!   the window: a change is worked out and saved with the state unlocked, then put in place at once
//!   ([`Licence::write`]), so a frame never waits on a save.
//! - [`Licence::activate`] binds the key to this computer's device key pair, made and saved before anything is
//!   sent.
//! - [`Licence::check`] proves the device key over a one-time challenge and renews the token; a definitive
//!   refusal (revoked, reset, expired, withdrawn) is kept, anything else ([`LicenceCheckFailed`]) changes
//!   nothing.
//! - A clock set back by more than an hour, at once or a little at a time, needs an online check; tokens are
//!   judged by the server's time, measured from the signed token at the last check.
//!
//! Keys, tokens and device keys are never logged.

use crate::TARGET;
use crate::base64url::b64decode;
use crate::claims::{Claims, from_timestamp};
use crate::ports::{
    LicenceCrypto, LicenceServer, LicenceStore, LicenceStoreError, PublicKey, Seed, TokenError,
};
use crate::state::LicenceState;
use crate::status::{LicenceKind, LicenceStatus, Refusal};
use bounty_board_core::Clock;
use jiff::{SignedDuration, Timestamp};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// How often the licence is checked online.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 3600);
/// [`Licence::save_time_seen`] saves the latest time seen once it moved this far: nothing next to the hour of
/// tolerance.
pub const SEEN_SAVE_STEP: SignedDuration = SignedDuration::from_mins(10);
/// What [`Licence::time_until_due`] answers when no check will ever be due (no activation).
pub const NOT_AGAIN: Duration = Duration::from_secs(36_500 * 24 * 3600);

/// The app as Clavren knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceConfig {
    /// The product code in Clavren.
    pub product: String,
    pub app_version: String,
    /// Shown to the seller, e.g. the computer's name.
    pub device_name: String,
    pub platform: String,
    pub check_interval: Duration,
}

/// Where the licence is kept, who it asks, how it signs, and what time it is.
#[derive(Clone)]
pub struct LicencePorts {
    pub store: Arc<dyn LicenceStore>,
    pub server: Arc<dyn LicenceServer>,
    pub crypto: Arc<dyn LicenceCrypto>,
    pub clock: Arc<dyn Clock>,
}

/// The state and what of it is on the disk.
pub(crate) struct Held {
    pub(crate) state: LicenceState,
    saved_latest: Option<Timestamp>,
    saved_rewound: i64,
    /// While a change is being saved: the times [`Licence::status`] saw meanwhile, seen again by the new state.
    seen_meanwhile: Option<Vec<Timestamp>>,
}

/// The app's licence.
pub struct Licence {
    pub(crate) config: LicenceConfig,
    pub(crate) ports: LicencePorts,
    unreadable: Option<String>,
    held: Mutex<Held>,
    /// One change at a time: held through its save, which `held` is not.
    writing: Mutex<()>,
}

impl Licence {
    /// Loads the saved state. State that is damaged or another Windows account's counts as none (the key is asked
    /// for again); state that exists but can't be read starts empty too, and is never overwritten.
    pub fn new(config: LicenceConfig, ports: LicencePorts) -> Self {
        let (state, unreadable) = load(ports.store.as_ref());
        let held = Held {
            saved_latest: state.latest_seen,
            saved_rewound: state.rewound_seconds,
            seen_meanwhile: None,
            state,
        };
        Self {
            config,
            ports,
            unreadable,
            held: Mutex::new(held),
            writing: Mutex::new(()),
        }
    }

    /// What this licence is for and on which computer.
    pub fn config(&self) -> &LicenceConfig {
        &self.config
    }

    /// Where it is kept, who it asks, how it signs, and what time it is.
    pub fn ports(&self) -> &LicencePorts {
        &self.ports
    }

    /// Why the saved licence couldn't be read at start, when it exists but couldn't be.
    pub fn unreadable(&self) -> Option<&str> {
        self.unreadable.as_deref()
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn now(&self) -> Timestamp {
        self.ports.clock.now()
    }

    /// The licence as far as this computer knows. Every time seen counts, locked or not, so a clock set back while
    /// the app is locked can't be waited out; [`save_time_seen`](Self::save_time_seen) writes it down.
    pub fn status(&self) -> LicenceStatus {
        let mut held = self.lock();
        let now = self.now();
        let outcome = self.offline(&held.state, now);
        held.state.saw(now);
        if let Some(seen) = &mut held.seen_meanwhile {
            seen.push(now);
        }
        outcome
    }

    pub(crate) fn offline(&self, state: &LicenceState, now: Timestamp) -> LicenceStatus {
        if let Some(refusal) = state.refusal {
            return refused(refusal, state.refusal_at);
        }
        let Some(token) = &state.token else {
            return LicenceStatus::of(if state.has_activation() {
                LicenceKind::NeedsCheck
            } else {
                LicenceKind::NeedsActivation
            });
        };
        if state.clock_set_back(now) {
            tracing::warn!(target: TARGET, "the clock is behind the latest time seen; the licence must be checked online");
            return LicenceStatus::of(LicenceKind::NeedsCheck);
        }
        match self.usable_claims(state, token, state.server_now(now)) {
            Ok(claims) => LicenceStatus {
                licence_expires_at: claims.lic_exp.map(from_timestamp),
                offline_until: Some(from_timestamp(claims.exp)),
                test: claims.test,
                ..LicenceStatus::of(LicenceKind::Licensed)
            },
            Err(error) => {
                tracing::info!(target: TARGET, "the saved licence token can't be used: {error}");
                LicenceStatus::of(LicenceKind::NeedsCheck)
            }
        }
    }

    pub(crate) fn usable_claims(
        &self,
        state: &LicenceState,
        token: &str,
        server_now: Timestamp,
    ) -> Result<Claims, TokenError> {
        let crypto = &self.ports.crypto;
        let claims = crypto.verify_token(token, &self.config.product, server_now.as_second())?;
        let public = self.public_key(state);
        if public.is_none_or(|public| claims.dev != crypto.device_hash(&public)) {
            return Err(TokenError::new("it belongs to another device"));
        }
        if Some(claims.act.as_str()) != state.activation_text() {
            return Err(TokenError::new("it belongs to another activation"));
        }
        Ok(claims)
    }

    /// The time by the licence server's clock, as last measured, for judging how near the token's end is.
    pub fn server_time(&self) -> Timestamp {
        let held = self.lock();
        held.state.server_now(self.now())
    }

    /// Saves the latest time seen once it moved [`SEEN_SAVE_STEP`] past the saved one, and any step back, so a
    /// clock set back between runs is noticed too.
    pub fn save_time_seen(&self) -> Result<(), LicenceStoreError> {
        self.write(
            |held| {
                let moved = match (held.state.latest_seen, held.saved_latest) {
                    (None, _) => false,
                    (Some(_), None) => true,
                    (Some(latest), Some(saved)) => latest.duration_since(saved) >= SEEN_SAVE_STEP,
                };
                let changed = moved || held.state.rewound_seconds != held.saved_rewound;
                Ok((changed.then(|| held.state.clone()), ()))
            },
            |error| error,
        )
    }

    /// How long until the next online check is due (zero when due now).
    ///
    /// # Panics
    /// When the last check plus the check interval is past the last moment a time can have: the Python app's
    /// `last_check + check_interval` raises `OverflowError` there, an unexpected failure. The checker logs it and
    /// tries again after the longest backoff, as Python's does.
    pub fn time_until_due(&self) -> Duration {
        let held = self.lock();
        let now = self.now();
        let state = &held.state;
        if state.activation.is_none() {
            return NOT_AGAIN; // none yet, or revoked for good: nothing to check
        }
        let settled = self.offline(state, now).licensed() || state.refusal.is_some();
        let Some(last_check) = state.last_check.filter(|_| settled) else {
            return Duration::ZERO;
        };
        if state.refusal.is_some() && last_check > now {
            return Duration::ZERO; // refused before the PC's clock was put back
        }
        // a refusal is an answer too: asked again at the usual pace, as an expiry may be extended
        let next = SignedDuration::try_from(self.config.check_interval)
            .ok()
            .and_then(|interval| last_check.checked_add(interval).ok());
        drop(held);
        let next = next.expect("date value out of range");
        Duration::try_from(next.duration_since(now)).unwrap_or(Duration::ZERO)
    }

    pub fn needs_check(&self) -> bool {
        self.time_until_due() == Duration::ZERO
    }

    /// This computer's public key, making and saving the device key first when there is none; an error when it
    /// can't be made (no random bytes) or saved.
    pub(crate) fn device_public_key(&self) -> Result<PublicKey, LicenceStoreError> {
        self.write(
            |held| {
                if let Some(public) = self.public_key(&held.state) {
                    return Ok((None, public));
                }
                let crypto = &self.ports.crypto;
                let seed = crypto.new_device_key().map_err(|error| {
                    tracing::error!(target: TARGET, "the device key can't be made: {error}");
                    LicenceStoreError::Failed(format!("the device key can't be made: {error}"))
                })?;
                let keyed = LicenceState {
                    device_key: Some(crate::b64encode(&seed)),
                    ..held.state.clone()
                };
                Ok((Some(keyed), crypto.public_key(&seed)))
            },
            |error| error,
        )
    }

    fn public_key(&self, state: &LicenceState) -> Option<PublicKey> {
        seed(state).map(|seed| self.ports.crypto.public_key(&seed))
    }

    /// Changes the state: `change` works out the new one from what is held (`None`: nothing to change) and what to
    /// answer, with the state locked; the new state is saved with it unlocked, so [`status`](Self::status) never
    /// waits on the disk, then put in place, having seen the times `status` saw meanwhile. One change runs at a
    /// time; a save that fails changes nothing (`failed` says why).
    pub(crate) fn write<T, E>(
        &self,
        change: impl FnOnce(&Held) -> Result<(Option<LicenceState>, T), E>,
        failed: impl FnOnce(LicenceStoreError) -> E,
    ) -> Result<T, E> {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let (next, answer) = {
            let mut held = self.lock();
            let (next, answer) = change(&held)?;
            let Some(next) = next else {
                return Ok(answer);
            };
            held.seen_meanwhile = Some(Vec::new());
            (next, answer)
        };
        let saved = self.save(&next);
        let mut held = self.lock();
        let seen = held.seen_meanwhile.take().unwrap_or_default();
        saved.map_err(failed)?;
        held.saved_latest = next.latest_seen;
        held.saved_rewound = next.rewound_seconds;
        let mut next = next;
        for time in seen {
            next.saw(time);
        }
        held.state = next;
        Ok(answer)
    }

    /// Saves `state`, unless the saved state couldn't be read at start (it is never overwritten).
    fn save(&self, state: &LicenceState) -> Result<(), LicenceStoreError> {
        if let Some(unreadable) = &self.unreadable {
            return Err(LicenceStoreError::Unreadable(unreadable.clone()));
        }
        self.ports.store.save(&state.to_json())
    }

    /// Replaces the state as the tests need it (an activation that changes during a check).
    #[cfg(test)]
    pub(crate) fn change_state(&self, change: impl FnOnce(&mut LicenceState)) {
        change(&mut self.lock().state);
    }
}

/// The saved state, and why it couldn't be read when it exists but couldn't be.
fn load(store: &dyn LicenceStore) -> (LicenceState, Option<String>) {
    match store.load() {
        Err(LicenceStoreError::Unreadable(reason)) => {
            tracing::error!(target: TARGET, "the saved licence can't be read ({reason}); it won't be overwritten");
            (LicenceState::default(), Some(reason))
        }
        Err(LicenceStoreError::Failed(reason)) => {
            tracing::warn!(target: TARGET, "the saved licence can't be read ({reason}); starting over");
            (LicenceState::default(), None)
        }
        Ok(None) => (LicenceState::default(), None),
        Ok(Some(raw)) => match LicenceState::from_json(&raw) {
            Ok(state) => (state, None),
            Err(error) => {
                tracing::warn!(target: TARGET, "the saved licence is damaged ({error}); starting over");
                (LicenceState::default(), None)
            }
        },
    }
}

/// The status a kept refusal locks the app in.
pub(crate) fn refused(refusal: Refusal, refusal_at: Option<Timestamp>) -> LicenceStatus {
    let kind = refusal.kind();
    LicenceStatus {
        licence_expires_at: refusal_at.filter(|_| kind == LicenceKind::Expired),
        ..LicenceStatus::of(kind)
    }
}

/// The device key's seed, when the state holds a whole one.
pub(crate) fn seed(state: &LicenceState) -> Option<Seed> {
    b64decode(state.device_key.as_deref()?)?.try_into().ok()
}
