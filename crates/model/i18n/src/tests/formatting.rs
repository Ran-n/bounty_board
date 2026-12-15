/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.289564
+ Revised: 	2026/12/15 10:34:29.454914
*/

//! Dates and numbers in each language.

use super::{all_languages, bundled_in, saturday};
use crate::{Moment, Translator};
use jiff::civil::date;
use proptest::prelude::*;

#[test]
fn test_every_date_style_formats_a_moment() {
    for code in all_languages() {
        let translator = bundled_in(code);
        let styles: Vec<String> = translator
            .keys(code)
            .iter()
            .filter(|(key, text)| key.starts_with("date.") && text.contains('%'))
            .map(|(key, _)| key["date.".len()..].to_owned())
            .collect();
        for wanted in [
            "month",
            "month_year",
            "day_month",
            "stamp",
            "weekday_date_time",
            "weekday_long",
        ] {
            assert!(
                styles.iter().any(|style| style == wanted),
                "{code} has no {wanted}"
            );
        }
        for style in &styles {
            let text = translator
                .format_date(Moment::from(saturday()), style)
                .expect("a full moment");
            assert!(!text.contains('%'), "{code} {style}: {text}");
        }
    }
}

#[test]
fn test_dates_follow_each_language() {
    let cases = [
        ("en", "weekday_date_time", "Sat 03 Oct 2026 09:05"),
        ("es", "weekday_long", "sábado 3 de octubre"),
        ("gl", "month_year", "outubro de 2026"),
        ("fr", "day_month", "3 oct."),
        ("de", "stamp", "3. Okt. 2026 09:05"),
        ("it", "weekday_day_month", "sab 03 ott"),
        ("ja", "weekday_date_time", "2026年10月3日(土) 09:05"),
    ];
    for (code, style, text) in cases {
        let written = bundled_in(code)
            .format_date(saturday().into(), style)
            .expect("a full moment");
        assert_eq!(written, text, "{code} {style}");
    }
}

#[test]
fn test_a_time_style_needs_a_time_of_day() {
    let error = Translator::bundled()
        .format_date(date(2026, 10, 3).into(), "stamp")
        .expect_err("no time of day");
    assert!(error.to_string().contains("time of day"), "{error}");
}

#[test]
fn test_decimals_use_the_language_separator() {
    assert_eq!(Translator::bundled().decimal(1.25, 1), "1.2");
    assert_eq!(bundled_in("es").decimal(1.26, 1), "1,3");
}

#[test]
fn test_a_percent_sign_in_a_date_style_is_written_as_itself() {
    let translator =
        Translator::from_sources([("en", r#"{"date": {"share": "%d%%"}}"#.to_owned())]);
    assert_eq!(
        translator.format_date(date(2026, 10, 5).into(), "share"),
        Ok("05%".to_owned())
    );
}

proptest! {
    #[test]
    fn property_every_count_has_a_plural_text_in_every_language(count in 0i64..10_000, index in 0usize..7) {
        let code = crate::LANGUAGES[index].0;
        let text = bundled_in(code).tn("count.tournaments", count, &[]);
        prop_assert!(text.contains(&count.to_string()), "{} {}: {}", code, count, text);
    }
}
