/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.444365
+ Revised: 	2026/12/20 11:52:10.316912
*/

//! Where Bounty Board keeps everything it writes: the Python app's folder, so an update keeps every file.
//!
//! All runtime data lives in one per-user folder, `%LOCALAPPDATA%\bounty_board`; `BOUNTY_BOARD_HOME` overrides
//! it, which the tests use to keep every run away from the real data.

use bounty_board_ui_workspace::Runner;
use std::{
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
        let named = std::env::var_os(HOME_ENV).filter(|value| !value.is_empty());
        let users = local_app_data()?.join(APP_FOLDER);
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

fn local_app_data() -> io::Result<PathBuf> {
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(local));
    }
    // The Python app's fallback off Windows.
    std::env::home_dir()
        .map(|home| home.join(".local").join("share"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no per-user data folder"))
}

#[cfg(test)]
mod tests {
    use super::DataFolder;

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
