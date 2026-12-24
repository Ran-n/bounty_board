/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.405952
+ Revised: 	2026/12/24 19:21:24.523483
*/

//! The command line. The 0.x app's start-at-logon entry runs `bounty-board.exe --minimized`, so that option is
//! kept from the first build: an updated copy must still start at logon.

use bounty_board_sign_in::child::{READ_PAGE, SIGN_IN};
use bounty_board_ui_shared::theme::Brightness;
use bounty_board_ui_workspace::Runner;
use bounty_board_windows::update::{all_users::REOPEN_FLAG, elevated::REPLACE_FLAG};
use std::ffi::OsString;

/// What a start of the program is: the app, or a web window's process, which only the app starts and which takes no
/// instance lock and no running mark. (A 0.x copy's update helper is the bridge zip's own program, `pythonw.exe`.)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    App(Options),
    /// A web window's process (`bounty-board.exe sign-in` or `… read-page`), started by the app.
    WebWindow(&'static str),
    /// The administrator helper of an update in a protected folder, with what follows its flag
    /// (`bounty-board.exe --replace-installed <download>`, and the closing process after a setup), started by the app.
    Replace(Vec<OsString>),
    /// What opens the app again after the setup of a copy for all users, with what follows its flag
    /// (`--reopen-after-setup <program> <log> <process>`), started by the closing app.
    Reopen(Vec<OsString>),
}

impl Entry {
    /// What `arguments` (after the program) ask for.
    pub fn parse(arguments: Vec<OsString>) -> Result<Self, &'static str> {
        match arguments.first().and_then(|first| first.to_str()) {
            Some(SIGN_IN) if arguments.len() == 1 => Ok(Self::WebWindow(SIGN_IN)),
            Some(READ_PAGE) if arguments.len() == 1 => Ok(Self::WebWindow(READ_PAGE)),
            Some(REPLACE_FLAG) => Ok(Self::Replace(arguments.into_iter().skip(1).collect())),
            Some(REOPEN_FLAG) => Ok(Self::Reopen(arguments.into_iter().skip(1).collect())),
            _ => Options::parse(arguments).map(Self::App),
        }
    }
}

/// How the window starts; asked both ways (an option and the environment), in the tray wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Start {
    #[default]
    Shown,
    /// Hidden in the tray (start at logon), when the app is licensed.
    Minimized,
}

/// What the run only prints, instead of opening the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Help,
    Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub start: Start,
    /// Who drives the run: a person, or the rendered tests (`--test-driver`: the window is cloaked and never
    /// takes the keyboard).
    pub runner: Runner,
    /// The look a test-driver run is drawn in, whatever the system's.
    pub appearance: Option<Brightness>,
    /// Help wins over the version when both are asked for.
    pub answer: Option<Answer>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            start: Start::Shown,
            runner: Runner::Person,
            appearance: None,
            answer: None,
        }
    }
}

const TEST_DRIVER: &str = "--test-driver";

pub const HELP: &str =
    "Bounty Board: One Piece Card Game events, store tournaments and products, with alerts.

Usage: bounty-board [--minimized]

  --minimized  Start hidden in the tray (used by \"start at logon\")
  --help       Show this help
  --version    Show the application version
";

/// Who drives a run started with `arguments`, whatever else is wrong with them: a test's must not fall back on the
/// user's data folder to say so.
pub fn runner(arguments: &[OsString]) -> Runner {
    if arguments.iter().any(|argument| argument == TEST_DRIVER) {
        Runner::TestDriver
    } else {
        Runner::Person
    }
}

impl Options {
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--minimized") => options.start = Start::Minimized,
                Some(TEST_DRIVER) => options.runner = Runner::TestDriver,
                Some("--appearance") => options.appearance = Some(appearance(arguments.next())?),
                Some("--help" | "-h") => options.answer = Some(Answer::Help),
                Some("--version" | "-V") => {
                    options.answer = options.answer.or(Some(Answer::Version));
                }
                _ => return Err("Unknown option. Run bounty-board --help to see the options."),
            }
        }
        if options.appearance.is_some() && options.runner != Runner::TestDriver {
            return Err("--appearance is for the rendered tests only (with --test-driver).");
        }
        Ok(options)
    }
}

fn appearance(value: Option<OsString>) -> Result<Brightness, &'static str> {
    match value.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("dark") => Ok(Brightness::Dark),
        Some("light") => Ok(Brightness::Light),
        _ => Err("--appearance takes dark or light."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Options, &'static str> {
        Options::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn entry_point_the_start_at_logon_option_of_0x_copies_is_understood() {
        assert_eq!(
            parse(&["--minimized"]).map(|o| o.start),
            Ok(Start::Minimized)
        );
        assert_eq!(parse(&[]).map(|o| o.start), Ok(Start::Shown));
    }

    #[test]
    fn entry_point_help_and_version_are_answered_help_first() {
        assert_eq!(parse(&["-V"]).map(|o| o.answer), Ok(Some(Answer::Version)));
        assert_eq!(
            parse(&["--version", "-h"]).map(|o| o.answer),
            Ok(Some(Answer::Help))
        );
        assert_eq!(
            parse(&["-h", "--version"]).map(|o| o.answer),
            Ok(Some(Answer::Help))
        );
    }

    #[test]
    fn entry_point_a_test_run_may_force_its_look_and_nothing_else_may() {
        let options = parse(&["--test-driver", "--appearance", "light"]).expect("a test run");
        assert_eq!(options.runner, Runner::TestDriver);
        assert_eq!(options.appearance, Some(Brightness::Light));
        assert!(parse(&["--appearance", "dark"]).is_err());
        assert!(parse(&["--test-driver", "--appearance", "blue"]).is_err());
        assert!(parse(&["--test-driver", "--appearance"]).is_err());
    }

    #[test]
    fn entry_point_a_test_run_is_one_whatever_else_is_asked() {
        let asked = |arguments: &[&str]| {
            let arguments: Vec<_> = arguments.iter().map(OsString::from).collect();
            runner(&arguments)
        };
        assert_eq!(asked(&["--nonsense", "--test-driver"]), Runner::TestDriver);
        assert_eq!(asked(&["--minimized"]), Runner::Person);
    }

    fn entry(arguments: &[&str]) -> Result<Entry, &'static str> {
        Entry::parse(arguments.iter().map(OsString::from).collect())
    }

    #[test]
    fn entry_point_the_web_windows_are_started_by_their_one_argument() {
        assert_eq!(entry(&["sign-in"]), Ok(Entry::WebWindow(SIGN_IN)));
        assert_eq!(entry(&["read-page"]), Ok(Entry::WebWindow(READ_PAGE)));
        assert_eq!(
            (SIGN_IN, READ_PAGE),
            ("sign-in", "read-page"),
            "the names the app starts them by"
        );
        assert!(
            entry(&["sign-in", "--minimized"]).is_err(),
            "nothing else goes with one"
        );
        assert_eq!(
            entry(&["--minimized"]),
            Ok(Entry::App(parse(&["--minimized"]).expect("an app")))
        );
        assert_eq!(entry(&[]), Ok(Entry::App(Options::default())));
    }

    #[test]
    fn entry_point_the_update_helper_takes_whatever_follows_its_flag() {
        let asked = |arguments: &[&str]| {
            let after = arguments.iter().map(OsString::from).collect();
            Ok(Entry::Replace(after))
        };
        let download = r"C:\data\updates\1.2.0\bounty-board.exe";
        assert_eq!(entry(&[REPLACE_FLAG, download]), asked(&[download]));
        assert_eq!(entry(&[REPLACE_FLAG]), asked(&[]), "the helper refuses it");
        assert!(
            entry(&["--minimized", REPLACE_FLAG, download]).is_err(),
            "only as the first argument"
        );
        assert_eq!(
            entry(&[REOPEN_FLAG, "app.exe"]),
            Ok(Entry::Reopen(vec!["app.exe".into()]))
        );
    }

    #[test]
    fn entry_point_an_unknown_option_is_refused() {
        assert!(parse(&["--project"]).is_err());
    }
}
