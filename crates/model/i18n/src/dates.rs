/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.016477
+ Revised: 	2026/12/20 03:03:02.071255
*/

//! Dates in a language's own patterns: `date.<style>` in the catalog, with the tokens the Python app uses.
//!
//! `%a`/`%A` weekday short/long, `%b`/`%B` month short/long, `%d`/`%e` day with/without a zero, `%m`/`%n` month
//! number with/without a zero, `%Y` year, `%H`/`%M` hour and minute, `%%` a percent sign.

use jiff::civil::{Date, DateTime};

/// What a date pattern formats: a day, or a day and a time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Date(Date),
    DateTime(DateTime),
}

impl From<Date> for Moment {
    fn from(date: Date) -> Self {
        Self::Date(date)
    }
}

impl From<DateTime> for Moment {
    fn from(moment: DateTime) -> Self {
        Self::DateTime(moment)
    }
}

impl Moment {
    pub fn date(self) -> Date {
        match self {
            Self::Date(date) => date,
            Self::DateTime(moment) => moment.date(),
        }
    }
}

/// A style that shows a time of day was given only a day.
#[derive(Debug, PartialEq, Eq)]
pub struct NeedsTimeOfDay {
    pub style: String,
}

impl std::fmt::Display for NeedsTimeOfDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "date style {:?} needs a time of day", self.style)
    }
}

impl std::error::Error for NeedsTimeOfDay {}

/// The calendar names a pattern draws on, already split from the catalog's comma lists.
pub struct Names<'a> {
    pub weekdays: Vec<&'a str>,
    pub weekdays_short: Vec<&'a str>,
    pub months: Vec<&'a str>,
    pub months_short: Vec<&'a str>,
}

/// `moment` written in `pattern`; `style` names the pattern in the error.
pub fn format(
    pattern: &str,
    moment: Moment,
    names: &Names<'_>,
    style: &str,
) -> Result<String, NeedsTimeOfDay> {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(code) => out.push_str(&token(code, moment, names, style)?),
            None => out.push('%'),
        }
    }
    Ok(out)
}

fn token(
    code: char,
    moment: Moment,
    names: &Names<'_>,
    style: &str,
) -> Result<String, NeedsTimeOfDay> {
    let date = moment.date();
    let weekday = usize::from(date.weekday().to_monday_zero_offset().unsigned_abs());
    let month = usize::from(date.month().unsigned_abs()) - 1;
    let pick =
        |list: &[&str], index: usize| list.get(index).copied().unwrap_or_default().to_owned();
    Ok(match code {
        'a' => pick(&names.weekdays_short, weekday),
        'A' => pick(&names.weekdays, weekday),
        'b' => pick(&names.months_short, month),
        'B' => pick(&names.months, month),
        'd' => format!("{:02}", date.day()),
        'e' => date.day().to_string(),
        'm' => format!("{:02}", date.month()),
        'n' => date.month().to_string(),
        'Y' => date.year().to_string(),
        'H' | 'M' => time_token(code, moment, style)?,
        '%' => "%".to_owned(),
        other => format!("%{other}"),
    })
}

fn time_token(code: char, moment: Moment, style: &str) -> Result<String, NeedsTimeOfDay> {
    let Moment::DateTime(moment) = moment else {
        return Err(NeedsTimeOfDay {
            style: style.to_owned(),
        });
    };
    let value = if code == 'H' {
        moment.hour()
    } else {
        moment.minute()
    };
    Ok(format!("{value:02}"))
}
