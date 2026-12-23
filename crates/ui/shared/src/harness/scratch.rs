/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.367777
+ Revised: 	2026/12/20 02:48:23.303920
*/

//! Scratch data folders outside the user's profile: the app shows and logs its data folder.

use std::path::{Path, PathBuf};

/// The folder scratch folders are made in, under the shared `Public` profile.
const SCRATCH_ROOT: &str = "bounty-board-tests";

/// A new scratch folder outside the user's profile, deleted when dropped.
///
/// The system temporary folder is inside the profile on Windows (`C:\Users\<name>\AppData\Local\Temp`), so
/// its path names the user, and the app shows and logs its data folder. The shared `Public` profile is
/// writable by every user and names nobody.
pub fn scratch() -> tempfile::TempDir {
    let public = std::env::var_os("PUBLIC")
        .map(PathBuf::from)
        .filter(|public| public.is_dir());
    let root = public
        .expect("PUBLIC names the shared profile folder")
        .join(SCRATCH_ROOT);
    std::fs::create_dir_all(&root).expect("the scratch root");
    let scratch = tempfile::tempdir_in(&root).expect("a scratch folder");
    let shown = scratch.path().to_string_lossy().to_lowercase();
    for term in personal_terms() {
        assert!(
            !shown.contains(&term),
            "the scratch folder {shown} would show who runs the tests"
        );
    }
    scratch
}

/// What would identify whoever runs the tests: their account name and their profile folder's.
fn personal_terms() -> Vec<String> {
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let folder = profile
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    [std::env::var("USERNAME").ok(), folder]
        .into_iter()
        .flatten()
        .map(|term| term.to_lowercase())
        .filter(|term| !term.is_empty())
        .collect()
}
