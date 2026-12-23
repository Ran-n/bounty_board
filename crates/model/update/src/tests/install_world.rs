/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.940749
+ Revised: 	2026/12/22 15:52:38.736668
*/

//! The world of the install tests: an app folder, an updates folder, and fakes of the downloader and installer.

use crate::{
    install::UpdateInstall,
    testing::{FakeUpdateDownloader, FakeUpdateInstaller},
};
use std::{path::PathBuf, sync::Arc};
use tempfile::TempDir;

pub(super) struct Installs {
    pub(super) _root: TempDir,
    pub(super) app: PathBuf,
    pub(super) updates: PathBuf,
    pub(super) downloader: Arc<FakeUpdateDownloader>,
    pub(super) installer: Arc<FakeUpdateInstaller>,
    pub(super) install: UpdateInstall,
}

impl Installs {
    /// A new `UpdateInstall` on the same folders and fakes (the app's next start).
    pub(super) fn restarted(&self) -> UpdateInstall {
        UpdateInstall::new(
            self.downloader.clone(),
            self.installer.clone(),
            &self.updates,
            "0.16.1",
        )
    }
}

/// Running 0.16.1 from `<tmp>/apps/Bounty Board`, with `<tmp>/data/updates` not made yet.
pub(super) fn installs() -> Installs {
    let root = tempfile::tempdir().unwrap();
    let app = root.path().join("apps").join("Bounty Board");
    std::fs::create_dir_all(&app).unwrap();
    let updates = root.path().join("data").join("updates");
    let downloader = Arc::new(FakeUpdateDownloader::default());
    let installer = Arc::new(FakeUpdateInstaller::new(Some(app.clone())));
    let install = UpdateInstall::new(downloader.clone(), installer.clone(), &updates, "0.16.1");
    Installs {
        _root: root,
        app,
        updates,
        downloader,
        installer,
        install,
    }
}

/// `<updates>/<version>/bounty-board.exe`, as a download leaves it.
pub(super) fn prepared(updates: &std::path::Path, version: &str) {
    let folder = updates.join(version);
    std::fs::create_dir_all(&folder).unwrap();
    crate::testing::fake_prepared(&folder.join(crate::names::EXECUTABLE), b"MZ").unwrap();
}

/// Windows refusing what the tests need it to refuse: a file held open so it can't be deleted, and a folder
/// held open so it can't be listed. Both are sharing refusals, which no privilege lifts: an administrator's run
/// (as on CI, where a deny ACL is read through anyway) is refused like any other.
#[cfg(windows)]
pub(super) mod refusals {
    use std::{fs::File, os::windows::fs::OpenOptionsExt, path::Path};

    const FILE_SHARE_READ: u32 = 1;
    /// Needed to open a folder at all; it lifts no access check unless the backup privilege is turned on.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

    /// `path` held open, readable by others but not deletable, until the handle is dropped.
    pub(in crate::tests) fn held(path: &Path) -> File {
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .unwrap()
    }

    /// `folder` held open, sharing nothing, until the handle is dropped: it is still seen as a folder (that look
    /// asks for no access), but a listing, which asks to read it, is refused.
    pub(in crate::tests) fn unlisted(folder: &Path) -> File {
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(folder)
            .unwrap()
    }
}
