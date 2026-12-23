/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.974213
+ Revised: 	2026/12/23 04:18:08.543823
*/

//! `test_notifiers.py`'s toast cases and `test_toast.py`: the XML and how a toast that isn't shown fails. The
//! Python app ran PowerShell with the XML in its environment; here WinRT reads it, and the PowerShell cases are
//! exempt (`scripts/rust_port_exempt/A4.txt` at tag `v1.0.0`).

use super::{message, msg};
use crate::toast::{ToastNotifier, ToastShower, WinRtToasts, toast_xml};
use bounty_board_alerts::{Notifier, NotifyError};
use bounty_board_core::log_capture::logs;
use bounty_board_settings::Settings;
use std::sync::{Arc, Mutex};

/// Records the XML of every toast, or fails each with `fail`.
#[derive(Default)]
pub(super) struct FakeShower {
    pub(super) shown: Mutex<Vec<String>>,
    fail: Option<String>,
}

impl ToastShower for FakeShower {
    fn show(&self, xml: &str) -> Result<(), String> {
        self.shown.lock().unwrap().push(xml.to_owned());
        self.fail.clone().map_or(Ok(()), Err)
    }
}

#[test]
fn test_toast_xml_escapes_and_limits_lines() {
    let lines: Vec<String> = (0..6).map(|i| format!("line {i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let xml = toast_xml(&message("A & B", &lines, "", "https://x/?a=1&b=2"));
    assert!(
        xml.contains("A &amp; B") && xml.contains(r#"launch="https://x/?a=1&amp;b=2""#),
        "{xml}"
    );
    assert!(
        xml.contains("line 3") && !xml.contains("line 4") && xml.contains("+2 more"),
        "{xml}"
    );
}

#[test]
fn test_toast_shows_the_xml_and_reports_failure() {
    // test_toast_runs_powershell_and_reports_failure, with WinRT showing the toast.
    let shower = Arc::new(FakeShower::default());
    ToastNotifier::new(shower.clone())
        .send(&msg(), &Settings::default())
        .unwrap();
    assert_eq!(*shower.shown.lock().unwrap(), [toast_xml(&msg())]);
    let failing = Arc::new(FakeShower {
        fail: Some("nope".to_owned()),
        ..FakeShower::default()
    });
    let (sent, logged) = logs(|| ToastNotifier::new(failing).send(&msg(), &Settings::default()));
    let NotifyError(shown) = sent.unwrap_err();
    assert!(
        shown.contains("Windows didn't show the notification") && !shown.contains("nope"),
        "{shown}"
    );
    assert!(logged.contains("nope"), "{logged}");
}

#[test]
fn test_toast_enabled_follows_setting() {
    let toast = ToastNotifier::windows();
    let off = Settings {
        toast_enabled: false,
        ..Settings::default()
    };
    assert!(!toast.is_enabled(&off));
    assert_eq!(toast.is_enabled(&Settings::default()), cfg!(windows));
    assert_eq!(toast.channel(), "toast");
}

/// Python's `HOSTILE`: typographic quotes, which PowerShell took as string delimiters.
pub(super) fn hostile() -> bounty_board_alerts::Message {
    message(
        "Luffy’s Deck’; Write-Output INJECTED; ‘",
        &["it's ‘quoted’ ‚here‛"],
        "",
        "",
    )
}

#[cfg(windows)]
#[test]
fn regression_winrt_reads_a_hostile_title_as_plain_text() {
    // test_powershell_reads_a_hostile_title_as_plain_text: the XML loads and every character is text.
    let document = crate::toast::load(&toast_xml(&hostile())).expect("the toast's XML loads");
    let texts = document.GetElementsByTagName(&"text".into()).unwrap();
    let title = texts.Item(0).unwrap().InnerText().unwrap().to_string();
    assert_eq!(title, hostile().title);
    let line = texts.Item(1).unwrap().InnerText().unwrap().to_string();
    assert_eq!(line, hostile().headlines[0]);
}

#[cfg(windows)]
#[test]
fn unit_xml_winrt_refuses_is_a_failed_toast() {
    let shown = WinRtToasts::new("com.breren.BountyBoard.Tests").show("<toast><unclosed></toast>");
    assert!(shown.is_err());
}

#[cfg(not(windows))]
#[test]
fn unit_no_toasts_outside_windows() {
    let shown = WinRtToasts::new("com.breren.BountyBoard.Tests").show("<toast/>");
    assert!(shown.unwrap_err().contains("outside Windows"));
}

#[cfg(windows)]
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn property_any_message_makes_a_toast_winrt_reads_back_as_text(
        title in "\\PC{0,40}",
        line in "\\PC{0,40}",
        link in "(https?://[a-z.]{1,10}/\\PC{0,10})?",
    ) {
        let xml = toast_xml(&message(&title, &[&line], "", &link));
        let document = crate::toast::load(&xml).expect("the toast's XML loads");
        let texts = document.GetElementsByTagName(&"text".into()).unwrap();
        let shown = texts.Item(0).unwrap().InnerText().unwrap().to_string();
        let kept: String = title.chars().filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r')).collect();
        proptest::prop_assert_eq!(shown.replace("\r\n", "\n").replace('\r', "\n"), kept.replace("\r\n", "\n").replace('\r', "\n"));
    }
}
