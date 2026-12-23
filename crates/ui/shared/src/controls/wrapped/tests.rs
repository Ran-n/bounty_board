/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 10:54:01.838139
+ Revised: 	2026/12/21 10:54:01.838139
*/

//! Lines broken between words, and a word too wide for any line cut between its letters.

use super::{broken, shape};
use gpui::{TestAppContext, TextStyle, px};

const SAID: &str = "Last check failed 5 min ago: the site took too long to answer, so nothing was read; the next \
                    check tries again";

fn lines(text: &'static str, width: Option<f32>, cx: &mut TestAppContext) -> Vec<String> {
    let cx = cx.add_empty_window();
    cx.update(|window, _| broken(text, width.map(px), &TextStyle::default(), window))
}

#[gpui::test]
fn unit_text_that_fits_is_one_line(cx: &mut TestAppContext) {
    assert_eq!(lines(SAID, Some(5000.0), cx), [SAID]);
    assert_eq!(lines(SAID, None, cx), [SAID]);
    assert_eq!(lines("", Some(50.0), cx), [""]);
}

#[gpui::test]
fn unit_lines_break_between_words_only(cx: &mut TestAppContext) {
    // Every word of it fits on a line of these.
    for width in [90.0, 120.0, 150.0, 200.0, 260.0] {
        let lines = lines(SAID, Some(width), cx);
        assert!(lines.len() > 1, "{width}: {lines:?}");
        assert_eq!(lines.join(" "), SAID, "{width}: every word, in order");
        let starts = lines.iter().filter_map(|line| line.chars().next());
        assert!(
            starts.clone().all(char::is_alphanumeric),
            "{width}: a line starts with a sign: {lines:?}"
        );
    }
}

#[gpui::test]
fn unit_a_word_longer_than_a_line_is_cut_between_its_letters(cx: &mut TestAppContext) {
    const LONG: &str = "https://example.test/a/very/long/address/that/fits/no/line";
    let text = format!("a {LONG} b");
    let cx = cx.add_empty_window();
    cx.update(|window, _| {
        let style = TextStyle::default();
        let lines = broken(&text, Some(px(60.0)), &style, window);
        assert!(lines.len() > 3, "{lines:?}");
        assert_eq!(lines.first().map(String::as_str), Some("a"));
        let letters = lines.concat().replace(' ', "");
        assert_eq!(letters, format!("a{LONG}b"), "every letter, in order");
        for line in &lines {
            let wide = shape(line, &style, window).width();
            assert!(wide <= px(60.0), "{line:?} is {wide:?} wide");
        }
    });
}
