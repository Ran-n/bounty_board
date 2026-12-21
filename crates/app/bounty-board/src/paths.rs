/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.444365
+ Revised: 	2026/12/21 14:16:46.114786
*/

//! Where Bounty Board keeps everything it writes: the Python app's folder, so an update keeps every file.
//!
//! All runtime data lives in one per-user folder, `%LOCALAPPDATA%\bounty_board`; `BOUNTY_BOARD_HOME` overrides
//! it, which the tests use to keep every run away from the real data.

use bounty_board_ui_workspace::Runner;
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

pub const APP_FOLDER: &str = "bounty_board";
pub const HOME_ENV: &str = "BOUNTY_BOARD_HOME";

/// The data folder's places, all under one root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFolder {
    root: PathBuf,
}

impl DataFolder {
    /// The folder `BOUNTY_BOARD_HOME` names, or the per-user one; created when missing. A UI test's run only ever gets
    /// one it names, and never the user's: refused before anything is written.
    pub fn locate(runner: Runner) -> io::Result<Self> {
        Self::locate_in(runner, &Places::of_this_run())
    }

    /// [`DataFolder::locate`] on the places `places` names.
    pub fn locate_in(runner: Runner, places: &Places) -> io::Result<Self> {
        let named = places.named.clone().filter(|value| !value.is_empty());
        let users = places.users()?;
        match (named, runner) {
            (Some(home), Runner::TestDriver) => Self::for_a_test(PathBuf::from(home), &users),
            (None, Runner::TestDriver) => Err(refused("--test-driver needs BOUNTY_BOARD_HOME")),
            (Some(home), Runner::Person) => Self::at(PathBuf::from(home)),
            (None, Runner::Person) => Self::at(users),
        }
    }

    /// The scratch folder `home`, unless it is the `users` one, in it or around it.
    fn for_a_test(home: PathBuf, users: &Path) -> io::Result<Self> {
        if !cfg!(feature = "test-driver") {
            return Err(refused("this build has no test driver"));
        }
        let (asked, real) = (settled(&home)?, settled(users)?);
        if asked.starts_with(&real) || real.starts_with(&asked) {
            return Err(refused("a test can't run on the user's own data"));
        }
        Self::at(home)
    }

    /// The data folder at `root`, created when missing.
    pub fn at(root: PathBuf) -> io::Result<Self> {
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn database(&self) -> PathBuf {
        self.root.join("bounty_board.db")
    }

    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    /// Where new versions are downloaded to.
    pub fn updates(&self) -> PathBuf {
        self.root.join("updates")
    }

    pub fn instance_lock(&self) -> PathBuf {
        self.root.join("instance.lock")
    }

    /// Where the running copy writes the port a second launch asks it to show itself on.
    pub fn instance_port(&self) -> PathBuf {
        self.root.join("instance.port")
    }
}

fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why)
}

/// `path` in full, links followed as far as it exists, in one case: two names of one folder compare equal.
fn settled(path: &Path) -> io::Result<PathBuf> {
    let whole = std::path::absolute(path)?;
    let existing = whole.ancestors().find(|part| part.exists());
    let settled = match existing {
        Some(existing) => {
            let rest = whole.strip_prefix(existing).map_err(io::Error::other)?;
            existing.canonicalize()?.join(rest)
        }
        None => whole,
    };
    Ok(PathBuf::from(settled.to_string_lossy().to_lowercase()))
}

/// What the data folder is looked for in: `BOUNTY_BOARD_HOME`, `LOCALAPPDATA` and the user's home folder.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub named: Option<OsString>,
    pub local: Option<OsString>,
    pub home: Option<PathBuf>,
}

impl Places {
    /// This run's.
    pub fn of_this_run() -> Self {
        Self {
            named: std::env::var_os(HOME_ENV),
            local: std::env::var_os("LOCALAPPDATA"),
            home: std::env::home_dir(),
        }
    }

    /// The per-user folder: in `LOCALAPPDATA`, else (the Python app's fallback off Windows) `~/.local/share`.
    fn users(&self) -> io::Result<PathBuf> {
        if let Some(local) = self.local.clone().filter(|value| !value.is_empty()) {
            return Ok(PathBuf::from(local).join(APP_FOLDER));
        }
        self.home
            .as_ref()
            .map(|home| home.join(".local").join("share").join(APP_FOLDER))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no per-user data folder"))
    }
}

#[cfg(test)]
mod tests {
    use super::{DataFolder, Places};
    use bounty_board_ui_workspace::Runner;
    use std::path::Path;

    /// The places of a run in `scratch`: none named, `LOCALAPPDATA` and the home folder in it.
    fn in_scratch(scratch: &Path) -> Places {
        Places {
            named: None,
            local: Some(scratch.join("local").into_os_string()),
            home: Some(scratch.join("home")),
        }
    }

    #[test]
    fn test_the_override_wins() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let places = Places {
            named: Some(scratch.path().join("over").into_os_string()),
            ..in_scratch(scratch.path())
        };
        let folder = DataFolder::locate_in(Runner::Person, &places).expect("located");
        assert_eq!(folder.root(), scratch.path().join("over"));
        assert!(scratch.path().join("over").is_dir());
        assert!(!scratch.path().join("local").exists());
    }

    #[test]
    fn test_local_app_data_on_windows() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let folder =
            DataFolder::locate_in(Runner::Person, &in_scratch(scratch.path())).expect("located");
        let expected = scratch.path().join("local").join("bounty_board");
        assert_eq!(folder.root(), expected);
        assert!(expected.is_dir());
    }

    #[test]
    fn test_falls_back_to_the_home_folder() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let places = Places {
            local: None,
            ..in_scratch(scratch.path())
        };
        let folder = DataFolder::locate_in(Runner::Person, &places).expect("located");
        let expected = scratch
            .path()
            .join("home")
            .join(".local")
            .join("share")
            .join("bounty_board");
        assert_eq!(folder.root(), expected);
        let nowhere = Places::default();
        assert!(DataFolder::locate_in(Runner::Person, &nowhere).is_err());
    }

    #[test]
    fn test_an_empty_override_is_ignored() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let places = Places {
            named: Some("".into()),
            ..in_scratch(scratch.path())
        };
        let folder = DataFolder::locate_in(Runner::Person, &places).expect("located");
        assert_eq!(
            folder.root(),
            scratch.path().join("local").join("bounty_board")
        );
        let empty_local = Places {
            local: Some("".into()),
            ..places
        };
        let folder = DataFolder::locate_in(Runner::Person, &empty_local).expect("located");
        assert_eq!(
            folder.root(),
            scratch
                .path()
                .join("home")
                .join(".local")
                .join("share")
                .join("bounty_board")
        );
    }

    #[test]
    fn test_files_and_folders_inside_it() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let places = Places {
            named: Some(scratch.path().as_os_str().to_owned()),
            ..in_scratch(scratch.path())
        };
        let folder = DataFolder::locate_in(Runner::Person, &places).expect("located");
        let root = scratch.path();
        assert_eq!(folder.database(), root.join("bounty_board.db"));
        assert_eq!(folder.settings(), root.join("settings.json"));
        assert_eq!(folder.instance_lock(), root.join("instance.lock"));
        assert_eq!(folder.logs(), root.join("logs"));
        // made on first use: when the log opens there
        crate::logging::PythonLog::open(&folder.logs(), None).expect("the log opens");
        assert!(root.join("logs").is_dir());
    }

    #[test]
    fn unit_a_driven_run_needs_a_folder_of_its_own() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let refused = DataFolder::locate_in(Runner::TestDriver, &in_scratch(scratch.path()));
        assert_eq!(
            refused.expect_err("refused").kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert!(!scratch.path().join("local").exists(), "nothing was made");
    }

    #[test]
    fn unit_a_test_never_gets_the_users_folder() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let users = scratch.path().join("bounty_board");
        let shouted = scratch.path().join("BOUNTY_BOARD");
        let around = scratch.path().to_owned();
        let roundabout = scratch.path().join("other").join("..").join("bounty_board");
        for home in [
            users.clone(),
            users.join("test"),
            shouted,
            around,
            roundabout,
        ] {
            let refused = DataFolder::for_a_test(home.clone(), &users);
            assert!(refused.is_err(), "{}", home.display());
        }
        assert!(!users.exists(), "nothing was made of it");
        let apart = scratch.path().join("bounty_board_test");
        assert!(DataFolder::for_a_test(apart, &users).is_ok());
    }

    #[test]
    fn unit_every_place_is_the_python_apps() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let folder = DataFolder::at(scratch.path().join("data")).expect("created");
        assert!(folder.root().is_dir());
        assert_eq!(folder.logs(), scratch.path().join("data").join("logs"));
        let names = [folder.database(), folder.settings(), folder.updates()]
            .map(|place| place.file_name().map(std::ffi::OsStr::to_owned));
        let expected = ["bounty_board.db", "settings.json", "updates"];
        assert_eq!(names, expected.map(|name| Some(name.into())));
        assert_eq!(
            folder.instance_lock().file_name().and_then(|n| n.to_str()),
            Some("instance.lock")
        );
        assert_eq!(
            folder.instance_port().file_name().and_then(|n| n.to_str()),
            Some("instance.port")
        );
    }
}
