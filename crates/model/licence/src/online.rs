/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.805711
+ Revised: 	2026/12/23 15:00:19.116040
*/

//! What the licence asks the Clavren server: activating a key on this computer, and the signed daily check.

use crate::TARGET;
use crate::base64url::{b64decode, b64encode};
use crate::claims::{NONCE_LENGTH, check_message, from_timestamp, unverified_claims};
use crate::key::normalize_key;
use crate::licence::{Licence, refused, seed};
use crate::ports::{LicenceStoreError, Seed, ServerAnswer, TokenError};
use crate::state::LicenceState;
use crate::status::{LicenceKind, LicenceStatus, Refusal};
use jiff::Timestamp;
use serde_json::{Value, json};
use std::time::Duration;

/// How long to wait when a rate-limited answer doesn't say.
pub const DEFAULT_RETRY_AFTER: u64 = 60;
/// The longest wait Python's `timedelta` holds, in whole seconds (`timedelta.max` is 999 999 999 days and a bit).
pub(crate) const LONGEST_PYTHON_WAIT: u64 = 999_999_999 * 86_400 + 86_399;
/// The longest device name the server takes, in characters.
const DEVICE_NAME_LENGTH: usize = 200;

/// An online check that couldn't decide anything (unreachable, rate limited, an unexpected answer, a state that
/// couldn't be saved). While the saved token is valid it changes nothing; the checker retries later.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct LicenceCheckFailed {
    pub reason: String,
    /// How long the server asked to wait, when it did.
    pub retry_after: Option<Duration>,
}

impl LicenceCheckFailed {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            retry_after: None,
        }
    }
}

const ACTIVATION_CHANGED: &str = "the activation changed during the check";

impl Licence {
    /// Activates `typed_key` on this computer (on a worker thread: it goes to the server).
    ///
    /// Fails when the device key couldn't be made or saved (then nothing was sent) or when the accepted activation
    /// couldn't be saved; trying again is safe, as the server knows this device again.
    ///
    /// # Panics
    /// When the server asks to wait past Python's longest `timedelta`, as the Python app raises `OverflowError`
    /// there (see `retry_after`): the caller takes it as a failure that went wrong unexpectedly.
    pub fn activate(&self, typed_key: &str) -> Result<LicenceStatus, LicenceStoreError> {
        let Some(key) = normalize_key(typed_key) else {
            return Ok(LicenceStatus::of(LicenceKind::InvalidKey));
        };
        let public = self.device_public_key()?;
        let device_name: String = self
            .config
            .device_name
            .chars()
            .take(DEVICE_NAME_LENGTH)
            .collect();
        let body = json!({
            "product": self.config.product,
            "key": key,
            "device_public_key": b64encode(&public),
            "device_name": if device_name.is_empty() { "computer".to_owned() } else { device_name },
            "platform": self.config.platform,
            "app_version": self.config.app_version,
        });
        let answer = match self.ports.server.post("/api/v1/activations", &body) {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(target: TARGET, "activation couldn't reach the licence server: {error}");
                return Ok(LicenceStatus::of(LicenceKind::Unreachable));
            }
        };
        if !matches!(answer.status, 200 | 201) {
            return Ok(activation_refused(&answer));
        }
        let (Some(activation), Some(token)) = (answer.text("activation"), answer.text("token"))
        else {
            tracing::error!(target: TARGET, "activation got HTTP {} without an activation and a token", answer.status);
            return Ok(LicenceStatus::of(LicenceKind::Unreachable));
        };
        self.keep_activation(activation, token)?;
        tracing::info!(target: TARGET, "licence activated");
        Ok(self.status())
    }

    /// Keeps an activation the server accepted, with its token when the app can run on it.
    fn keep_activation(&self, activation: &str, token: &str) -> Result<(), LicenceStoreError> {
        self.write(
            |held| {
                let now = self.now();
                let mut activated = LicenceState {
                    activation: Some(activation.to_owned()),
                    refusal: None,
                    refusal_at: None,
                    token: None,
                    ..held.state.clone()
                };
                if let Err(error) = self.accept_token(&mut activated, token, now) {
                    // kept as activated: the next check asks again
                    tracing::error!(target: TARGET, "the activation's token can't be used: {error}");
                    activated.last_check = Some(now);
                }
                Ok((Some(activated), ()))
            },
            |error| error,
        )
    }

    /// Asks the server whether the licence still holds and renews the token. A definitive answer is kept and
    /// returned; anything else fails and changes nothing.
    ///
    /// # Panics
    /// As [`Licence::activate`], when the server asks to wait past Python's longest `timedelta`; the checker
    /// logs it and tries again after the longest backoff.
    pub fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed> {
        let (activation, seed) = {
            let held = self.lock();
            (held.state.activation.clone(), seed(&held.state))
        };
        let (Some(activation), Some(seed)) = (activation, seed) else {
            return Ok(LicenceStatus::of(LicenceKind::NeedsActivation));
        };
        let challenge = self.post(
            &format!("/api/v1/activations/{activation}/challenges"),
            &json!({}),
        )?;
        if challenge.status != 200 {
            return self.keep_refusal(&activation, &challenge);
        }
        let body = self.proof(&activation, &seed, &challenge)?;
        let answer = self.post(&format!("/api/v1/activations/{activation}/checks"), &body)?;
        if answer.status != 200 {
            return self.keep_refusal(&activation, &answer);
        }
        let Some(token) = answer.text("token") else {
            return Err(LicenceCheckFailed::new(format!(
                "HTTP {} without a token",
                answer.status
            )));
        };
        self.renew(&activation, token)?;
        tracing::info!(target: TARGET, "licence checked");
        Ok(self.status())
    }

    /// The check's body: the challenge answered, signed with the device key.
    fn proof(
        &self,
        activation: &str,
        seed: &Seed,
        challenge: &ServerAnswer,
    ) -> Result<Value, LicenceCheckFailed> {
        let challenge_id = challenge.text("challenge");
        let nonce_text = challenge.text("nonce");
        let nonce = nonce_text
            .and_then(b64decode)
            .filter(|nonce| nonce.len() == NONCE_LENGTH);
        let (Some(challenge_id), Some(nonce_text), Some(nonce)) = (challenge_id, nonce_text, nonce)
        else {
            return Err(LicenceCheckFailed::new("the challenge is malformed"));
        };
        let message = check_message(activation, challenge_id, &nonce);
        let signature = self.ports.crypto.sign(seed, message.as_bytes());
        Ok(json!({
            "challenge": challenge_id,
            "nonce": nonce_text,
            "signature": b64encode(&signature),
            "app_version": self.config.app_version,
        }))
    }

    /// Takes the renewed token, unless the activation changed meanwhile.
    fn renew(&self, activation: &str, token: &str) -> Result<(), LicenceCheckFailed> {
        self.write(
            |held| {
                if held.state.activation.as_deref() != Some(activation) {
                    return Err(LicenceCheckFailed::new(ACTIVATION_CHANGED));
                }
                let mut renewed = LicenceState {
                    refusal: None,
                    refusal_at: None,
                    ..held.state.clone()
                };
                self.accept_token(&mut renewed, token, self.now())
                    .map_err(|error| {
                        LicenceCheckFailed::new(format!("the renewed token can't be used: {error}"))
                    })?;
                Ok((Some(renewed), ()))
            },
            not_saved,
        )
    }

    fn post(&self, path: &str, body: &Value) -> Result<ServerAnswer, LicenceCheckFailed> {
        self.ports.server.post(path, body).map_err(|error| {
            LicenceCheckFailed::new(format!("the licence server couldn't be reached: {error}"))
        })
    }

    /// Keeps a definitive refusal; anything else is temporary.
    fn keep_refusal(
        &self,
        activation: &str,
        answer: &ServerAnswer,
    ) -> Result<LicenceStatus, LicenceCheckFailed> {
        let code = answer.text("error");
        let refusal = match code {
            Some("licence_revoked" | "activation_revoked") => Refusal::Revoked,
            Some("licence_expired") => Refusal::Expired,
            Some("product_unavailable") => Refusal::ProductUnavailable,
            Some("rate_limited") => {
                return Err(LicenceCheckFailed {
                    reason: "the licence server asked to wait".to_owned(),
                    retry_after: Some(retry_after(answer)),
                });
            }
            _ => {
                let code = code.unwrap_or("None");
                return Err(LicenceCheckFailed::new(format!(
                    "HTTP {} ({code})",
                    answer.status
                )));
            }
        };
        let refusal_at = self.keep(activation, refusal)?;
        tracing::warn!(target: TARGET, "the licence server refused the licence: {refusal}");
        Ok(refused(refusal, refusal_at))
    }

    /// Saves `refusal` for `activation`, unless a new activation happened meanwhile; when the licence ended.
    fn keep(
        &self,
        activation: &str,
        refusal: Refusal,
    ) -> Result<Option<Timestamp>, LicenceCheckFailed> {
        self.write(
            |held| {
                if held.state.activation.as_deref() != Some(activation) {
                    return Err(LicenceCheckFailed::new(ACTIVATION_CHANGED));
                }
                let mut kept = held.state.clone();
                if refusal == Refusal::Expired {
                    let claims = kept.token.as_deref().and_then(unverified_claims);
                    // The first refusal drops the token: a later one keeps the date that told.
                    if let Some(ended) = claims.and_then(|claims| claims.lic_exp) {
                        kept.refusal_at = Some(from_timestamp(ended));
                    }
                }
                kept.token = None;
                kept.refusal = Some(refusal);
                kept.last_check = Some(self.now());
                if refusal == Refusal::Revoked {
                    // over for good; a new key (or the same one, after a reset) starts afresh
                    kept.activation = None;
                }
                let refusal_at = kept.refusal_at;
                Ok((Some(kept), refusal_at))
            },
            not_saved,
        )
    }

    /// Takes `token` into `state` with the clock measured anew; leaves `state` as it was when the app can't run on
    /// it.
    fn accept_token(
        &self,
        state: &mut LicenceState,
        token: &str,
        now: Timestamp,
    ) -> Result<(), TokenError> {
        let claims =
            unverified_claims(token).ok_or_else(|| TokenError::new("it is not a token"))?;
        let mut accepted = state.clone();
        accepted.accept_clock(now, claims.iat);
        self.usable_claims(&accepted, token, accepted.server_now(now))?;
        accepted.token = Some(token.to_owned());
        *state = accepted;
        Ok(())
    }
}

/// A check whose answer couldn't be saved: it changes nothing, and the checker retries later.
fn not_saved(error: LicenceStoreError) -> LicenceCheckFailed {
    LicenceCheckFailed::new(format!("the licence couldn't be saved: {error}"))
}

/// What an activation the server turned down means.
fn activation_refused(answer: &ServerAnswer) -> LicenceStatus {
    let code = answer.text("error");
    let kind = match code {
        Some("invalid_key") => LicenceKind::InvalidKey,
        Some("already_activated") => LicenceKind::AlreadyActivatedElsewhere,
        Some("licence_revoked") => LicenceKind::Revoked,
        Some("licence_expired") => LicenceKind::Expired,
        Some("product_unavailable") => LicenceKind::ProductUnavailable,
        Some("rate_limited") => {
            return LicenceStatus {
                retry_after: Some(retry_after(answer)),
                ..LicenceStatus::of(LicenceKind::RateLimited)
            };
        }
        _ => {
            let code = code.unwrap_or("None");
            tracing::error!(target: TARGET, "activation failed: HTTP {} ({code})", answer.status);
            LicenceKind::Unreachable
        }
    };
    LicenceStatus::of(kind)
}

/// The wait a rate-limited answer asks for.
///
/// # Panics
/// When it is past Python's longest `timedelta` (999 999 999 days): the Python app's `_retry_after` raises
/// `OverflowError` there, an unexpected failure. The checker logs it and tries again after the longest backoff,
/// as Python's does; an activation or a check asked for by hand fails as one that went wrong unexpectedly.
fn retry_after(answer: &ServerAnswer) -> Duration {
    let seconds = answer.retry_after.unwrap_or(DEFAULT_RETRY_AFTER);
    assert!(
        seconds <= LONGEST_PYTHON_WAIT,
        "days={}; must have magnitude <= 999999999",
        seconds / 86_400
    );
    Duration::from_secs(seconds)
}
