/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:08.739973
+ Revised: 	2026/12/20 15:58:08.739973
*/

//! The licence in words for the user: what each status means and what to do about it, on the licence screen, and the
//! licence's standing as the Settings tab shows it (`ui/views/licence.py`'s `status_text` and `licence_lines`).

use crate::{TARGET, status::LicenceKind, status::LicenceStatus};
use bounty_board_i18n::{Moment, Translator};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use std::time::Duration;

/// Who to ask for a key, or for help with one.
pub const SUPPORT_EMAIL: &str = "ran.hash@proton.me";
/// What a key looks like.
pub const KEY_HINT: &str = "BRN-XXXX-XXXX-XXXX-XXXX";
/// The longest key that can be typed.
pub const LONGEST_KEY: usize = 40;
/// Settings warns when the saved licence runs out within this, without an online check.
pub const OFFLINE_WARNING: SignedDuration = SignedDuration::from_hours(5 * 24);

/// Whether what is said is a problem, to be told in the colour of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Problem,
}

/// How a status is said on the licence screen: being asked for a key, or to go online, is no problem yet.
pub fn tone_of(kind: LicenceKind) -> Tone {
    match kind {
        LicenceKind::NeedsActivation | LicenceKind::NeedsCheck => Tone::Plain,
        _ => Tone::Problem,
    }
}

/// What the Settings tab says of the licence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// It holds, and for how long; or why it doesn't.
    pub headline: String,
    pub tone: Tone,
    /// How long it works without internet, when that is known.
    pub offline: Option<(String, Tone)>,
}

/// The licence's words in one language, with dates on one clock.
pub struct LicenceWords<'a> {
    translator: &'a Translator,
    zone: TimeZone,
}

/// The words in the language in use, on this PC's clock.
pub fn words() -> LicenceWords<'static> {
    LicenceWords::new(bounty_board_i18n::shared(), TimeZone::system())
}

/// The minutes to say of a wait: whole, as Python rounds them, and one at least.
fn minutes(wait: Option<Duration>) -> u64 {
    let seconds = wait.unwrap_or_default().as_secs_f64();
    let rounded = (seconds / 60.0).round_ties_even();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number of minutes, never negative; a float past the largest one reads as that"
    )]
    let whole = rounded as u64;
    whole.max(1)
}

impl<'a> LicenceWords<'a> {
    pub fn new(translator: &'a Translator, zone: TimeZone) -> Self {
        Self { translator, zone }
    }

    fn t(&self, key: &str) -> String {
        self.translator.t(key, &[("email", &SUPPORT_EMAIL)])
    }

    /// `key`'s text, its `{date}` being `moment`'s.
    fn dated(&self, key: &str, moment: Timestamp) -> String {
        let date = self.date(moment);
        let values: [(&str, &dyn std::fmt::Display); 2] =
            [("date", &date), ("email", &SUPPORT_EMAIL)];
        self.translator.t(key, &values)
    }

    pub(crate) fn date(&self, moment: Timestamp) -> String {
        let moment = Moment::from(self.zone.to_datetime(moment));
        let written = self.translator.format_date(moment, "date");
        written.unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "a date can't be shown: {error}");
            moment.date().to_string()
        })
    }

    /// What to tell the user about `status`.
    pub fn status_text(&self, status: &LicenceStatus) -> String {
        match (status.kind, status.licence_expires_at) {
            (LicenceKind::Expired, Some(ended)) => self.dated("licence.status.expired_on", ended),
            (LicenceKind::RateLimited, _) => {
                let minutes = minutes(status.retry_after);
                let values: [(&str, &dyn std::fmt::Display); 1] = [("minutes", &minutes)];
                self.translator.t("licence.status.rate_limited", &values)
            }
            (kind, _) => self.t(&format!("licence.status.{kind}")),
        }
    }

    /// The licence as Settings shows it, `now` being the licence server's time: active (and whether it is a test
    /// licence), until when, and how long it keeps working offline, with a warning when that is near.
    pub fn standing(&self, status: &LicenceStatus, now: Timestamp) -> Standing {
        if !status.licensed() {
            return Standing {
                headline: self.status_text(status),
                tone: Tone::Problem,
                offline: None,
            };
        }
        let kind = if status.test {
            self.t("licence.settings.test")
        } else {
            self.t("licence.settings.active")
        };
        let ends = match status.licence_expires_at {
            Some(ends) => self.dated("licence.settings.ends", ends),
            None => self.t("licence.settings.permanent"),
        };
        Standing {
            headline: format!("{kind} · {ends}"),
            tone: Tone::Plain,
            offline: status.offline_until.map(|until| self.offline(until, now)),
        }
    }

    fn offline(&self, until: Timestamp, now: Timestamp) -> (String, Tone) {
        if until.duration_since(now) < OFFLINE_WARNING {
            let warning = self.dated("licence.settings.offline_warning", until);
            (warning, Tone::Problem)
        } else {
            (self.dated("licence.settings.offline", until), Tone::Plain)
        }
    }
}
