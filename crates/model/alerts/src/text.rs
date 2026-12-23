/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:20.856581
+ Revised: 	2026/12/15 21:05:20.448190
*/

//! The words alerts share: how far off a day is, a field change as "Field: old → new", dates in the language's
//! patterns, and the lines every detail is built from. [`AlertText`] writes in one translator's language; the
//! app uses the shared one ([`AlertText::shared`]).

use crate::TARGET;
use crate::alert::Alert;
use bounty_board_core::events::FieldChange;
use bounty_board_core::money::Money;
use bounty_board_i18n::{Moment, Translator, Value};
use bounty_board_products::products::{PRODUCT_FIELDS, shown_value_in as product_value};
use bounty_board_stores::fields::shown_value_in as store_value;
use jiff::Timestamp;
use jiff::tz::TimeZone;

/// The stored form of a free entry (`model/stores`' fields write it so).
const FREE: &str = "Free";

/// Writes alerts in one translator's language.
#[derive(Clone, Copy)]
pub struct AlertText<'t> {
    pub(crate) tr: &'t Translator,
}

impl<'t> AlertText<'t> {
    pub fn new(tr: &'t Translator) -> Self {
        Self { tr }
    }

    /// In the language in use (the app's shared translator).
    pub fn shared() -> AlertText<'static> {
        AlertText::new(bounty_board_i18n::shared())
    }

    pub(crate) fn t(&self, key: &str) -> String {
        self.tr.t(key, &[])
    }

    pub(crate) fn tv(&self, key: &str, values: &[Value<'_>]) -> String {
        self.tr.t(key, values)
    }

    /// `"  "` and a line of the catalog's `alert.line.*` with its `{value}`.
    pub(crate) fn line(&self, key: &str, value: &str) -> String {
        format!(
            "  {}",
            self.tv(&format!("alert.line.{key}"), &[("value", &value)])
        )
    }

    /// Display name of a tracked field (`date_text` → "Date").
    pub fn field_label(&self, name: &str) -> String {
        self.tr.label("field", name)
    }

    /// One field change as "Field: old → new", values in the language in use.
    pub fn change_line(&self, change: &FieldChange) -> String {
        let empty = self.t("alert.empty");
        let product = PRODUCT_FIELDS.iter().any(|(name, _)| *name == change.field);
        let shown = |stored: &str| {
            let value = if product {
                product_value(self.tr, &change.field, stored)
            } else {
                store_value(self.tr, &change.field, stored)
            };
            if value.is_empty() {
                empty.clone()
            } else {
                value
            }
        };
        let (old, new) = (shown(&change.old), shown(&change.new));
        let field = self.field_label(&change.field);
        self.tv(
            "alert.change",
            &[("field", &field), ("old", &old), ("new", &new)],
        )
    }

    /// Every change, one indented line each.
    pub(crate) fn changes_text(&self, changes: &[FieldChange]) -> String {
        changes
            .iter()
            .map(|change| format!("  {}", self.change_line(change)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// How far off a day is: "TODAY", "TOMORROW" or "in 3d".
    pub(crate) fn when(&self, days_left: i64) -> String {
        match days_left {
            0 => self.t("alert.today"),
            1 => self.t("alert.tomorrow"),
            days => self.tv("alert.in_days", &[("days", &days)]),
        }
    }

    /// `moment` in the language's `style`; its plain form (and an error logged) when the language can't write it.
    pub(crate) fn date(&self, moment: impl Into<Moment>, style: &str) -> String {
        let moment = moment.into();
        let plain = match moment {
            Moment::Date(day) => day.to_string(),
            Moment::DateTime(at) => at.to_string(),
        };
        self.tr.format_date(moment, style).unwrap_or_else(|error| {
            tracing::error!(target: TARGET, "a date can't be shown in {style}: {error}");
            plain
        })
    }

    /// `moment` on this PC's clock, in `style` (registration openings).
    pub(crate) fn local(&self, moment: Timestamp, style: &str) -> String {
        self.date(TimeZone::system().to_datetime(moment), style)
    }

    /// The entry fee as the store event's card shows it ("Free" for zero); empty when unknown.
    pub(crate) fn fee(&self, fee: Option<&Money>) -> String {
        let stored = fee.map_or_else(String::new, |fee| {
            if fee.amount_minor == 0 {
                FREE.to_owned()
            } else {
                fee.label()
            }
        });
        store_value(self.tr, "entry_fee", &stored)
    }
}

/// `alert` with `why` (what the alert means for the user) as the line after its heading.
pub(crate) fn explained(alert: Alert, why: &str) -> Alert {
    let (heading, rest) = alert.detail.split_once('\n').unwrap_or((&alert.detail, ""));
    let detail = [heading, &format!("  {why}"), rest].join("\n");
    Alert { detail, ..alert }
}
