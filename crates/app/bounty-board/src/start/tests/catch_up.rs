/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:24:34.548292
+ Revised: 	2026/12/23 17:38:37.153017
*/

//! A copy an older updater swapped: its own version's setup is downloaded behind the window at one start, and run in
//! place of the next.

use super::person::{Spoken, persons};
use crate::{
    composition::{nowhere, scratch},
    failure::tests::Recorded,
    one_language::language_alone,
    options::Start,
    paths::DataFolder,
    start::{
        World,
        real::{
            catch_up::{caught_up, keep_own_setup},
            newer::tests::{Fakes, RUNNING},
        },
    },
};
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use bounty_board_update::{
    Release, Reopen,
    names::{Build, SETUP_KEPT},
    testing::release,
};
use std::{path::PathBuf, sync::Arc, thread::JoinHandle};

/// The updater of a swapped installed copy, on a settings file in `folder`.
fn swapped(folder: &DataFolder) -> (Fakes, Arc<JsonSettingsRepository>) {
    let own = Release {
        build: Build::Setup,
        ..release(RUNNING)
    };
    let settings = Arc::new(JsonSettingsRepository::open(folder.settings()));
    let app = folder.root().join("app");
    let fakes = Fakes::new(Ok(own), settings.clone(), Some(app), &folder.updates());
    *fakes.installer.build.lock().expect("not poisoned") = Build::Setup;
    *fakes.installer.swapped.lock().expect("not poisoned") = true;
    (fakes, settings)
}

fn keep(fakes: &Fakes, settings: &JsonSettingsRepository) -> Option<JoinHandle<()>> {
    keep_own_setup(&fakes.updater.checker, &fakes.updater.installs, settings)
}

fn kept(folder: &DataFolder) -> PathBuf {
    folder.updates().join(RUNNING).join(SETUP_KEPT)
}

#[test]
fn test_a_swapped_copy_downloads_its_own_setup_behind_the_window() {
    let (_scratch, folder) = scratch();
    let (fakes, settings) = swapped(&folder);
    let check = |on| settings.update(&mut |s| s.updates.check = on);
    check(false).expect("not locked");
    assert!(
        keep(&fakes, &settings).is_none(),
        "the user switched the checks off"
    );
    check(true).expect("not locked");
    let thread = keep(&fakes, &settings).expect("a thread");
    thread.join().expect("it ends");
    assert!(kept(&folder).is_file());
    *fakes.installer.swapped.lock().expect("not poisoned") = false;
    assert!(keep(&fakes, &settings).is_none(), "its setup ran");
    assert_eq!(fakes.feed.calls(), 1);
    settings.close();
}

#[test]
fn test_the_next_start_runs_the_kept_setup_before_its_window_and_ends() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (_scratch, folder) = scratch();
    let mut real = persons(&folder, nowhere(), &Arc::new(Recorded::default()));
    real.build().expect("built");
    let mut services = real.built().expect("the use cases").clone();
    let (quit, quits) = async_channel::unbounded();
    assert!(
        !caught_up(&services, Start::Shown, Some(&quit)),
        "nothing is kept"
    );
    let (fakes, settings) = swapped(&folder);
    let thread = keep(&fakes, &settings).expect("a thread");
    thread.join().expect("it ends");
    services.installs = fakes.updater.installs.clone();
    assert!(!caught_up(&services, Start::Minimized, None), "no way out");
    assert!(caught_up(&services, Start::Minimized, Some(&quit)));
    assert_eq!(quits.try_recv(), Ok("this version's own setup, run once"));
    assert_eq!(
        *fakes.installer.caught_up.lock().expect("not poisoned"),
        [(kept(&folder), RUNNING.to_owned(), Reopen::Tray)]
    );
    assert!(!caught_up(&services, Start::Shown, Some(&quit)), "once");
    settings.close();
}
