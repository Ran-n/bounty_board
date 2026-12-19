/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.124159
+ Revised: 	2026/12/16 00:14:08.853268
*/

//! Fakes of the install's ports: the downloader and the installer.

use super::locked;
use crate::{
    names::EXECUTABLE,
    ports::{UpdateDownloader, UpdateError, UpdateInstaller, UpdateProblem, Watch},
    release::Release,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// A gate a fake waits at until it is opened (Python's `threading.Event` in the role of `hold`).
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn open(&self) {
        *locked(&self.0.0) = true;
        self.0.1.notify_all();
    }

    /// Waits until it is opened, or `limit` passes; whether it was opened (Python's `Event.wait`).
    pub fn wait(&self, limit: Duration) -> bool {
        let open = locked(&self.0.0);
        let (open, _) = self
            .0
            .1
            .wait_timeout_while(open, limit, |open| !*open)
            .unwrap_or_else(PoisonError::into_inner);
        *open
    }
}

/// What the fake download does instead of finishing.
#[derive(Debug, Clone)]
pub enum Outcome {
    Finish,
    Fail(UpdateError),
    /// A bug: the download panics with this message.
    Panic(String),
}

/// "Downloads" a release into `<target>/bounty-board.exe`, reporting `steps` of progress out of `total`; or
/// fails as `outcome` says. With a `hold` it waits at the gate after each step.
pub struct FakeUpdateDownloader {
    pub total: Mutex<Option<u64>>,
    pub steps: Mutex<Vec<u64>>,
    pub outcome: Mutex<Outcome>,
    pub hold: Mutex<Option<Gate>>,
    pub calls: Mutex<Vec<(String, PathBuf)>>,
}

impl Default for FakeUpdateDownloader {
    fn default() -> Self {
        Self {
            total: Mutex::new(Some(1000)),
            steps: Mutex::new(vec![0, 250, 500, 1000]),
            outcome: Mutex::new(Outcome::Finish),
            hold: Mutex::new(None),
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl FakeUpdateDownloader {
    pub fn set_outcome(&self, outcome: Outcome) {
        *locked(&self.outcome) = outcome;
    }

    pub fn calls(&self) -> Vec<(String, PathBuf)> {
        locked(&self.calls).clone()
    }
}

impl UpdateDownloader for FakeUpdateDownloader {
    fn download(
        &self,
        release: &Release,
        target_dir: &Path,
        watch: Watch<'_>,
    ) -> Result<PathBuf, UpdateError> {
        locked(&self.calls).push((release.version.to_string(), target_dir.to_path_buf()));
        let (total, steps, hold) = (
            *locked(&self.total),
            locked(&self.steps).clone(),
            locked(&self.hold).clone(),
        );
        for done in steps {
            (watch.progress)(done, total);
            if let Some(gate) = &hold {
                // Longer than any wait for a stop, so a test that stops while it is held sees it still running.
                gate.wait(Duration::from_secs(60));
            }
        }
        match locked(&self.outcome).clone() {
            Outcome::Fail(error) => return Err(error),
            Outcome::Panic(message) => panic!("{message}"),
            Outcome::Finish => {}
        }
        let program = target_dir.join(EXECUTABLE);
        std::fs::create_dir_all(target_dir)
            .and_then(|()| std::fs::write(&program, b"MZ new"))
            .map_err(|error| fake_disk(&error))?;
        Ok(program)
    }
}

fn fake_disk(error: &std::io::Error) -> UpdateError {
    UpdateError::new(UpdateProblem::Disk, error.to_string())
}

/// The release build's folder (`None` = a build from source); records each start, or fails it.
pub struct FakeUpdateInstaller {
    pub app: Mutex<Option<PathBuf>>,
    pub writable: Mutex<bool>,
    pub started: Mutex<Vec<(PathBuf, PathBuf, String)>>,
    pub error: Mutex<Option<UpdateError>>,
    pub left: Mutex<Option<PathBuf>>,
    pub order: Arc<Mutex<Vec<&'static str>>>,
}

impl FakeUpdateInstaller {
    pub fn new(app: Option<PathBuf>) -> Self {
        Self {
            app: Mutex::new(app),
            writable: Mutex::new(true),
            started: Mutex::new(Vec::new()),
            error: Mutex::new(None),
            left: Mutex::new(None),
            order: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn started(&self) -> Vec<(PathBuf, PathBuf, String)> {
        locked(&self.started).clone()
    }

    pub fn order(&self) -> Vec<&'static str> {
        locked(&self.order).clone()
    }
}

impl UpdateInstaller for FakeUpdateInstaller {
    fn app_folder(&self) -> Option<PathBuf> {
        locked(&self.app).clone()
    }

    fn can_write(&self, _folder: &Path) -> bool {
        *locked(&self.writable)
    }

    fn leftovers(&self) -> Vec<PathBuf> {
        locked(&self.left)
            .iter()
            .filter(|left| left.exists())
            .cloned()
            .collect()
    }

    fn start(&self, prepared: &Path, target: &Path, old_version: &str) -> Result<(), UpdateError> {
        locked(&self.order).push("helper");
        if let Some(error) = locked(&self.error).clone() {
            return Err(error);
        }
        let start = (
            prepared.to_path_buf(),
            target.to_path_buf(),
            old_version.to_owned(),
        );
        locked(&self.started).push(start);
        Ok(())
    }
}
