/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.086288
+ Revised: 	2026/12/23 15:00:14.951770
*/

//! Ported from `tests/application/test_failures.py`: every kind of failure reading a source in words for the
//! user, in every language, and never the error's own text.

use crate::failures::{
    DISK_FULL_WINDOWS, Os, Refusal, SecretVaultError, Source, SourceError, failure_text,
    failure_text_in, is_disk_full_error, is_not_found_error, is_permission_error, os_failure_key,
    os_failure_text, os_failure_text_in, unexpected_failure_text, unexpected_failure_text_in,
};
use crate::log_capture::logs;
use bounty_board_i18n::{LANGUAGES, Translator};
use std::{error::Error, fmt, io, sync::Arc};

const RAW: &str = "https://internal.test/api: HTTP 503 KeyError 'x'";

/// A failure no source explains (Python's `KeyError`, `ZeroDivisionError`).
#[derive(Debug)]
struct Bug(String);

impl fmt::Display for Bug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for Bug {}

/// A refusal with wording of its own (the TCG+ refusals).
#[derive(Debug)]
struct Full;

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(RAW)
    }
}

impl Refusal for Full {
    fn reason(&self, _translator: &Translator) -> String {
        "The event is full.".to_owned()
    }
}

fn errors() -> Vec<Box<dyn Error>> {
    vec![
        Box::new(SourceError::Unreachable(RAW.to_owned())),
        Box::new(SourceError::Layout(RAW.to_owned())),
        Box::new(SourceError::Missing(RAW.to_owned())),
        Box::new(SourceError::SignedOut(RAW.to_owned())),
        Box::new(SecretVaultError(RAW.to_owned())),
        Box::new(Bug(RAW.to_owned())),
        Box::new(Bug(format!("division by zero: {RAW}"))),
    ]
}

fn in_language(code: &str) -> Translator {
    let translator = Translator::bundled();
    translator.choose(code);
    translator
}

/// The failure of a kind (`unreachable`, `layout`, `missing`, `signed_out`, `vault`, `refused`, else a bug).
fn failure(kind: &str) -> Box<dyn Error> {
    let raw = RAW.to_owned();
    match kind {
        "unreachable" => Box::new(SourceError::Unreachable(raw)),
        "layout" => Box::new(SourceError::Layout(raw)),
        "missing" => Box::new(SourceError::Missing(raw)),
        "signed_out" => Box::new(SourceError::SignedOut(raw)),
        "vault" => Box::new(SecretVaultError(raw)),
        "refused" => Box::new(SourceError::Refused(Arc::new(Full))),
        _ => Box::new(Bug(raw)),
    }
}

const KINDS: [(&str, Source, &str); 8] = [
    (
        "unreachable",
        Source::TcgPlus,
        "Couldn't reach TCG+. Check the internet connection",
    ),
    (
        "unreachable",
        Source::OfficialSite,
        "Couldn't reach the One Piece site.",
    ),
    (
        "layout",
        Source::OfficialSite,
        "The One Piece site sent an answer the app doesn't understand",
    ),
    (
        "missing",
        Source::TcgPlus,
        "TCG+ no longer has this page: it may have been removed.",
    ),
    (
        "signed_out",
        Source::TcgPlus,
        "TCG+ no longer accepts the sign-in.",
    ),
    (
        "vault",
        Source::TcgPlus,
        "Windows Credential Manager couldn't be read or written.",
    ),
    (
        "bug",
        Source::TcgPlus,
        "Something went wrong inside the app. The details are in the log.",
    ),
    ("refused", Source::TcgPlus, "The event is full."),
];

#[test]
fn test_each_kind_of_failure_reads_as_what_happened() {
    let english = in_language("en");
    for (kind, source, text) in KINDS {
        let said = failure_text_in(&english, failure(kind).as_ref(), source);
        assert!(said.starts_with(text), "{said}");
    }
}

#[test]
fn test_no_language_shows_the_raw_error_or_a_placeholder() {
    for (code, _) in LANGUAGES {
        let translator = in_language(code);
        for source in Source::ALL {
            for error in errors() {
                let (text, logged) = logs(|| failure_text_in(&translator, error.as_ref(), source));
                assert!(!text.contains(RAW) && !text.contains('{'), "{code}: {text}");
                let first: String = text.chars().take(1).collect();
                assert_eq!(first, first.to_uppercase(), "{code}: {text}");
                assert!(logged.is_empty(), "{code}: {logged}"); // every key exists and fills
            }
        }
    }
}

#[test]
fn test_a_name_opening_the_sentence_is_capitalised() {
    let spanish = in_language("es");
    let text = failure_text_in(
        &spanish,
        &SourceError::Layout(RAW.into()),
        Source::OfficialSite,
    );
    assert!(text.starts_with("La web de One Piece ha enviado"), "{text}");
}

#[test]
fn test_windows_refusing_a_file_says_why() {
    let english = in_language("en");
    let cases = [
        (
            io::Error::new(io::ErrorKind::PermissionDenied, "Access is denied"),
            "Windows didn't allow it (no permission there).",
        ),
        (
            io::Error::new(io::ErrorKind::NotFound, "No such file"),
            "The file or folder isn't there any more.",
        ),
        (
            io::Error::new(io::ErrorKind::StorageFull, "No space left on device"),
            "The disk is full.",
        ),
        (
            io::Error::new(io::ErrorKind::InvalidInput, "Invalid argument"),
            "Windows refused it. The details are in the log.",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(os_failure_text_in(&english, &error), text);
    }
}

#[test]
fn test_a_full_disk_is_told_by_its_windows_code_too() {
    let english = in_language("en");
    for code in DISK_FULL_WINDOWS {
        // The rule itself, on any host: an error Windows raised with this code is a full disk.
        let error = io::Error::from_raw_os_error(code);
        let key = os_failure_key(&error, Os::Windows);
        assert_eq!(english.t(key, &[]), "The disk is full.", "{code}");
        let on_this_host = if Os::HOST == Os::Windows {
            "The disk is full."
        } else {
            "Windows refused it. The details are in the log."
        };
        assert_eq!(os_failure_text_in(&english, &error), on_this_host, "{code}");
    }
    assert_eq!(DISK_FULL_WINDOWS, [39, 112]);
}

#[test]
fn test_no_language_shows_the_raw_os_error() {
    for (code, _) in LANGUAGES {
        let translator = in_language(code);
        let errors = [
            io::Error::new(io::ErrorKind::PermissionDenied, RAW),
            io::Error::new(io::ErrorKind::NotFound, RAW),
            io::Error::new(io::ErrorKind::StorageFull, RAW),
            io::Error::other(RAW),
        ];
        for error in errors {
            let (text, logged) = logs(|| os_failure_text_in(&translator, &error));
            assert!(
                !text.contains(RAW) && !text.contains('{') && logged.is_empty(),
                "{code}: {text}"
            );
        }
    }
}

#[test]
fn test_a_failure_no_source_explains_is_the_vault_or_a_bug() {
    let english = in_language("en");
    let vault = unexpected_failure_text_in(&english, &SecretVaultError("locked".into()));
    assert_eq!(vault, english.t("failure.vault", &[]));
    assert_eq!(
        unexpected_failure_text_in(&english, &Bug("x".into())),
        english.t("failure.bug", &[])
    );
    // A source's failure needs its source.
    let down = unexpected_failure_text_in(&english, &SourceError::Unreachable("down".into()));
    assert_eq!(down, english.t("failure.bug", &[]));
}

#[test]
fn test_a_refusal_without_wording_of_its_own_gives_its_message_as_the_reason() {
    let SourceError::Refused(refusal) = SourceError::refused("The event is full.") else {
        panic!("not a refusal");
    };
    assert_eq!(refusal.reason(&in_language("en")), "The event is full.");
    assert_eq!(refusal.to_string(), "The event is full.");
}

#[test]
fn unit_the_shared_translator_words_failures_too() {
    // The process-wide language is English unless a test chooses another; none in this crate does.
    let error = SourceError::Missing(RAW.into());
    assert!(
        failure_text(&error, Source::Releases)
            .starts_with("GitHub / GitLab no longer has this page")
    );
    assert_eq!(
        unexpected_failure_text(&SecretVaultError(RAW.into())),
        in_language("en").t("failure.vault", &[])
    );
    let denied = io::Error::new(io::ErrorKind::PermissionDenied, RAW);
    assert_eq!(
        os_failure_text(&denied),
        "Windows didn't allow it (no permission there)."
    );
    assert_eq!(SourceError::Layout(RAW.into()).to_string(), RAW);
}

#[test]
fn unit_a_busy_file_on_windows_is_a_permission_error_as_python_reads_it() {
    let sharing_violation = io::Error::from_raw_os_error(32);
    assert_eq!(is_permission_error(&sharing_violation), cfg!(windows));
    assert!(!is_permission_error(&io::Error::other("busy")));
}

#[test]
fn unit_each_kind_of_refusal_is_told_by_its_kind_on_any_system() {
    let missing = io::Error::new(io::ErrorKind::NotFound, "gone");
    let full = io::Error::new(io::ErrorKind::StorageFull, "full");
    assert!(is_not_found_error(&missing) && !is_not_found_error(&full));
    assert!(is_disk_full_error(&full) && !is_disk_full_error(&missing));
    // A Windows code means it only on Windows: elsewhere the same number is an errno.
    let sharing = io::Error::from_raw_os_error(32);
    assert_eq!(os_failure_key(&sharing, Os::Windows), "failure.os.denied");
    assert_eq!(is_permission_error(&sharing), Os::HOST == Os::Windows);
    let path_missing = io::Error::from_raw_os_error(3);
    assert_eq!(
        os_failure_key(&path_missing, Os::Windows),
        "failure.os.not_found"
    );
}
