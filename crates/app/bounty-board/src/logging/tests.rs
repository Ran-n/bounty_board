/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.331937
+ Revised: 	2026/12/23 15:00:12.718002
*/

//! Ported from `tests/bootstrap/test_logging_setup.py` where the case is the same in Rust; the cases about
//! Python's root logger, Flet's loggers and `warnings` have no Rust counterpart. The level `LOG_LEVEL` asks for is
//! tried on a subscriber of the test's own at the level [`starting_level`] gives it, as `init` does, with `LOG_LEVEL`
//! given rather than set (the subscriber and the environment are process-wide). The Detailed log switch is tried on a
//! [`LevelSwitch`] of such a subscriber too.

use super::{
    Asked, ERRORS_LOG, LevelSwitch, MAIN_LOG, PythonLog, RotatingFile, asked_level, filter,
    line::Home, starting_level, subscriber,
};
use bounty_board_settings::Settings;
use std::path::{Path, PathBuf};
use tracing_subscriber::layer::SubscriberExt;

fn read(folder: &Path, name: &str) -> String {
    std::fs::read_to_string(folder.join(name)).unwrap_or_default()
}

/// Run `log` with the files in a scratch folder, the home folder given, at the level given.
fn logged_with(home: Option<PathBuf>, level: &str, log: impl FnOnce()) -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let layer = PythonLog::open(folder.path(), home).expect("the log files open");
    let subscriber = tracing_subscriber::registry()
        .with(filter(level))
        .with(layer);
    tracing::subscriber::with_default(subscriber, log);
    folder
}

#[test]
fn test_app_lines_reach_the_main_file_with_thread_name() {
    let folder = logged_with(
        None,
        "info",
        || tracing::info!(target: "bounty_board::x", "hello there"),
    );
    let thread = std::thread::current()
        .name()
        .map(str::to_owned)
        .expect("test threads are named");
    let main = read(folder.path(), MAIN_LOG);
    let line = main
        .lines()
        .find(|line| line.contains("hello there"))
        .unwrap_or_else(|| panic!("no line in {main}"));
    assert!(
        line.contains(&format!("[INFO    ] {thread} bounty_board.x: hello there")),
        "{line}"
    );
    let millis = line.get(20..23).unwrap_or_default();
    assert!(
        line.get(19..20) == Some(".")
            && millis.len() == 3
            && millis.bytes().all(|byte| byte.is_ascii_digit()),
        "no milliseconds in {line}"
    );
    assert!(
        !read(folder.path(), ERRORS_LOG).contains("hello there"),
        "an INFO line reached the errors file"
    );
}

#[test]
fn test_errors_file_holds_warning_and_up_only() {
    let folder = logged_with(None, "info", || {
        tracing::info!(target: "bounty_board::x", "only main");
        tracing::warn!(target: "bounty_board::x", "both files");
        tracing::error!(target: "bounty_board::x", "also both");
    });
    let (main, errors) = (
        read(folder.path(), MAIN_LOG),
        read(folder.path(), ERRORS_LOG),
    );
    assert!(
        main.contains("only main") && main.contains("both files") && main.contains("also both")
    );
    assert!(
        !errors.contains("only main")
            && errors.contains("both files")
            && errors.contains("also both")
    );
    assert!(
        errors.contains("[WARNING ] ") && errors.contains("[ERROR   ] "),
        "{errors}"
    );
}

#[test]
fn test_third_party_warnings_reach_the_files_and_info_does_not() {
    let folder = logged_with(None, "debug", || {
        tracing::info!(target: "gpui::window", "chatter");
        tracing::warn!(target: "gpui::window", "a real problem");
        tracing::debug!(target: "bounty_board::x", "own detail");
    });
    let main = read(folder.path(), MAIN_LOG);
    assert!(
        !main.contains("chatter") && main.contains("a real problem") && main.contains("own detail")
    );
    let errors = read(folder.path(), ERRORS_LOG);
    assert!(
        errors.contains("a real problem") && !errors.contains("chatter"),
        "a third-party warning reaches the errors file too: {errors}"
    );
}

#[test]
fn test_level_from_env() {
    assert_eq!(asked_level(None), Asked::Nothing);
    assert_eq!(
        asked_level(Some(" debug ")),
        Asked::Level {
            python: "DEBUG".into(),
            tracing: "debug"
        }
    );
}

/// `LOG_LEVEL=debug` lets the app's detail through from the start, as `init` reads it.
#[test]
fn test_log_level_env_overrides() {
    let level = starting_level(&asked_level(Some("debug")));
    let folder = logged_with(None, level, || {
        tracing::debug!(target: "bounty_board::x", "fine detail");
    });
    assert!(read(folder.path(), MAIN_LOG).contains("fine detail"));
    let quiet = logged_with(None, starting_level(&asked_level(None)), || {
        tracing::debug!(target: "bounty_board::x", "fine detail");
    });
    assert!(!read(quiet.path(), MAIN_LOG).contains("fine detail"));
    assert_eq!(starting_level(&asked_level(Some("verbose"))), "info");
}

#[test]
fn test_a_log_level_that_names_none_falls_back_to_info_and_says_so() {
    for asked in ["VERBOSE", "trace", "7"] {
        assert_eq!(
            asked_level(Some(asked)),
            Asked::Unknown(asked.to_uppercase())
        );
    }
}

#[test]
fn test_the_home_folder_is_written_as_a_tilde_in_lines_and_tracebacks() {
    let home = PathBuf::from(r"C:\Users\Somebody");
    let folder = logged_with(Some(home.clone()), "info", || {
        tracing::info!(target: "bounty_board::x", "database {}", home.join(r"AppData\bounty_board.db").display());
        tracing::info!(target: "bounty_board::x", "as a repr {:?} and with slashes C:/Users/Somebody/b", home.join("a"));
        tracing::info!(target: "bounty_board::x", "in other letters {}", home.join("c").display().to_string().to_uppercase());
        tracing::error!(target: "bounty_board::x", error = %format!("can't open {}", home.join("settings.json").display()), "saving failed");
    });
    let written = read(folder.path(), MAIN_LOG) + &read(folder.path(), ERRORS_LOG);
    assert!(
        !written.contains("Somebody") && !written.contains("SOMEBODY"),
        "{written}"
    );
    assert!(
        written.contains(r"database ~\AppData\bounty_board.db")
            && written.contains("with slashes ~/b")
    );
    assert!(written.contains(r"can't open ~\settings.json"), "{written}");
}

#[test]
fn unit_a_home_folder_of_one_part_is_never_replaced() {
    assert!(Home::new(Path::new("C:\\")).is_none());
}

#[test]
fn regression_a_home_folder_whose_small_letters_take_more_bytes_is_still_hidden() {
    let home = Home::new(Path::new(r"C:\Users\İlker")).expect("a home folder");
    assert_eq!(home.tilde(r"open C:\Users\İlker\a.db İ"), r"open ~\a.db İ");
    assert_eq!(home.tilde("c:/users/İLKER/b"), "~/b");
    assert_eq!(home.tilde(r"C:\Users\İlk"), r"C:\Users\İlk");
    let plain = Home::new(Path::new(r"C:\Users\ana")).expect("a home folder");
    assert_eq!(plain.tilde(r"C:\Users\ANA\İ.db"), r"~\İ.db");
}

#[cfg(windows)]
#[test]
fn regression_a_rotation_that_fails_loses_no_line() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = tempfile::tempdir().expect("a scratch folder");
    let mut file = RotatingFile::open(folder.path().join(MAIN_LOG), 40, 3).expect("opened");
    file.write_line(b"line one, thirty bytes long...\n")
        .expect("written");
    let old = folder.path().join(format!("{MAIN_LOG}.1"));
    // Another program holds the old file and lets nobody delete it.
    let held = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .share_mode(1)
        .open(&old)
        .expect("held");
    file.write_line(b"line two\n").expect_err("no rotation");
    file.write_line(b"line three\n").expect_err("no rotation");
    let written = read(folder.path(), MAIN_LOG);
    assert!(
        written.contains("line two") && written.contains("line three"),
        "{written}"
    );
    drop(held);
    file.write_line(b"line four\n").expect("rotated");
    assert_eq!(read(folder.path(), MAIN_LOG), "line four\n");
}

#[test]
fn test_the_main_log_rotates_and_keeps_a_few_old_files() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join(MAIN_LOG);
    let mut file = RotatingFile::open(path, 400, 3).expect("opened");
    for number in 0..60 {
        file.write_line(format!("line {number:03} {}\n", "x".repeat(40)).as_bytes())
            .expect("written");
    }
    drop(file);
    let mut names: Vec<String> = std::fs::read_dir(folder.path())
        .expect("listed")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    let expected: Vec<String> = std::iter::once(MAIN_LOG.to_owned())
        .chain((1..=3).map(|n| format!("{MAIN_LOG}.{n}")))
        .collect();
    assert_eq!(names, expected);
    for name in &names {
        assert!(
            std::fs::metadata(folder.path().join(name))
                .expect("a file")
                .len()
                <= 400,
            "{name}"
        );
    }
    assert!(read(folder.path(), MAIN_LOG).contains("line 059"));
}

/// Run `switching` on the app's subscriber at `level`, as the start leaves it, writing to a scratch folder.
fn switched(level: &'static str, switching: impl FnOnce(&mut LevelSwitch)) -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let log = PythonLog::open(folder.path(), None).expect("the log files open");
    let (subscriber, changes) = subscriber(level, log);
    let mut switch = LevelSwitch {
        changes: Some(changes),
        level,
    };
    tracing::subscriber::with_default(subscriber, || switching(&mut switch));
    folder
}

/// The settings with the Detailed log switch on.
fn detailed() -> Settings {
    Settings {
        debug_log: true,
        ..Settings::default()
    }
}

#[test]
fn test_apply_level_switches_to_debug_and_back() {
    let folder = switched("info", |switch| {
        switch.apply(&detailed(), &Asked::Nothing);
        assert_eq!(switch.level(), "debug");
        tracing::debug!(target: "bounty_board::x", "deep detail");
        switch.apply(&Settings::default(), &Asked::Nothing);
        assert_eq!(switch.level(), "info");
        tracing::debug!(target: "bounty_board::x", "detail once off");
    });
    let text = read(folder.path(), MAIN_LOG);
    let at = |line: &str| {
        text.find(line)
            .unwrap_or_else(|| panic!("no {line:?}: {text}"))
    };
    assert!(at("detailed log on") < at("deep detail"), "{text}");
    assert!(at("deep detail") < at("detailed log off"), "{text}");
    assert!(!text.contains("detail once off"), "{text}");
}

#[test]
fn test_apply_level_logs_nothing_when_unchanged() {
    let folder = switched("info", |switch| {
        switch.apply(&Settings::default(), &Asked::Nothing);
        assert_eq!(switch.level(), "info");
    });
    assert!(!read(folder.path(), MAIN_LOG).contains("detailed log"));
}

#[test]
fn test_env_level_wins_over_the_switch() {
    let asked = asked_level(Some("WARNING"));
    let folder = switched("warn", |switch| {
        switch.apply(&detailed(), &asked);
        assert_eq!(switch.level(), "warn");
        tracing::info!(target: "bounty_board::x", "an ordinary line");
    });
    let text = read(folder.path(), MAIN_LOG);
    assert!(
        !text.contains("an ordinary line") && !text.contains("detailed log"),
        "{text}"
    );
}

#[test]
fn test_third_parties_stay_at_warning_in_debug() {
    let folder = switched("info", |switch| {
        switch.apply(&detailed(), &Asked::Nothing);
        tracing::debug!(target: "gpui::window", "gpui internals");
        tracing::info!(target: "gpui::window", "gpui chatter");
        tracing::debug!(target: "bounty_board::x", "own detail");
    });
    let text = read(folder.path(), MAIN_LOG);
    assert!(
        !text.contains("gpui internals") && !text.contains("gpui chatter"),
        "{text}"
    );
    assert!(text.contains("own detail"), "{text}");
}

/// Python's header reads its logger's effective level when the diagnostics zip is made: with the Detailed log switch
/// on and no `LOG_LEVEL`, it says DEBUG, and INFO again once the switch is off.
#[test]
fn regression_the_header_names_the_level_the_detailed_log_switch_set() {
    let data = Path::new(r"D:\data");
    switched("info", |switch| {
        let header = |switch: &LevelSwitch| {
            crate::run_header::header_lines(data, &Asked::Nothing, switch.level())
        };
        assert!(header(switch).iter().any(|line| line == "log level INFO"));
        switch.apply(&detailed(), &Asked::Nothing);
        let on = header(switch);
        assert!(on.iter().any(|line| line == "log level DEBUG"), "{on:?}");
        switch.apply(&Settings::default(), &Asked::Nothing);
        assert!(header(switch).iter().any(|line| line == "log level INFO"));
    });
}
