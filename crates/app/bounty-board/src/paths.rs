/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.444365
+ Revised: 	2026/12/15 10:34:28.658230
*/

//! Where Bounty Board keeps everything it writes: the Python app's folder, so an update keeps every file.
//!
//! All runtime data lives in one per-user folder, `%LOCALAPPDATA%\bounty_board`; `BOUNTY_BOARD_HOME` overrides
//! it, which the tests use to keep every run away from the real data.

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
    /// The folder `BOUNTY_BOARD_HOME` names, or the per-user one; created when missing.
    pub fn locate() -> io::Result<Self> {
        let root = match std::env::var_os(HOME_ENV).filter(|value| !value.is_empty()) {
            Some(home) => PathBuf::from(home),
            None => local_app_data()?.join(APP_FOLDER),
        };
        Self::at(root)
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

    pub fn instance_lock(&self) -> PathBuf {
        self.root.join("instance.lock")
    }

    /// Where the running copy writes the port a second launch asks it to show itself on.
    pub fn instance_port(&self) -> PathBuf {
        self.root.join("instance.port")
    }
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
    fn unit_every_place_is_the_python_apps() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let folder = DataFolder::at(scratch.path().join("data")).expect("created");
        assert!(folder.root().is_dir());
        assert_eq!(folder.logs(), scratch.path().join("data").join("logs"));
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
