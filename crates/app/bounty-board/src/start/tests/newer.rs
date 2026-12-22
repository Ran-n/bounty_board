/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:53:29.050117
+ Revised: 	2026/12/22 16:14:09.545398
*/

//! A person's start on a database a newer version wrote (`SCHEMA_VERSION + 1`): the update is offered at once, the
//! version skipped and the automatic check off in the settings file notwithstanding, and the start ends for it
//! without the newer-data box; with nothing to offer, the box is shown as before.

use super::person::{Spoken, not_the_systems, persons};
use crate::{
    composition::{nowhere, scratch},
    failure::tests::Recorded,
    one_language::language_alone,
    paths::DataFolder,
    start::{
        Real, World,
        real::newer::tests::{Answering, Fakes, OUT},
    },
};
use bounty_board_database::SCHEMA_VERSION;
use bounty_board_settings::{JsonSettingsRepository, SettingsRepository};
use bounty_board_update::testing::release;
use std::{sync::Arc, time::Duration};

/// `folder`'s database, as a version one schema newer left it, and its settings file skipping [`OUT`] with the
/// automatic check off.
fn newer_data(folder: &DataFolder) {
    drop(bounty_board_database::Database::open(folder.database()).expect("a database"));
    let newer = format!("UPDATE schema_version SET version = {}", SCHEMA_VERSION + 1);
    rusqlite::Connection::open(folder.database())
        .and_then(|raw| raw.execute_batch(&newer))
        .expect("a newer version upgraded it");
    let settings = JsonSettingsRepository::open(folder.settings());
    settings
        .update(&mut |s| {
            s.updates.skipped = OUT.to_owned();
            s.updates.check = false;
        })
        .expect("not locked");
    assert!(settings.flush(Duration::from_secs(10)), "written");
    settings.close();
}

/// A person's world on `folder`, offering with fakes on its settings file and answering `answer`.
fn offering(
    folder: &DataFolder,
    error_box: &Arc<Recorded>,
    answer: Result<bool, String>,
) -> (
    Real,
    Fakes,
    Arc<std::sync::Mutex<Vec<String>>>,
    async_channel::Receiver<&'static str>,
) {
    let settings = Arc::new(JsonSettingsRepository::open(folder.settings()));
    let app = folder.root().join("app");
    let fakes = Fakes::new(Ok(release(OUT)), settings, Some(app), &folder.updates());
    let question = Answering::with(answer);
    let asked = question.asked.clone();
    let (quit, quits) = async_channel::unbounded();
    let real = persons(folder, nowhere(), error_box).updating(
        fakes.updater.clone(),
        Box::new(question),
        quit,
    );
    (real, fakes, asked, quits)
}

#[test]
fn regression_newer_data_offers_the_skipped_update_with_the_check_off_and_quits_for_it() {
    // The start ended with the newer-data box and the app quit: the updater, there for this case, was never asked.
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let other = not_the_systems();
    let (_scratch, folder) = scratch();
    newer_data(&folder);
    let error_box = Arc::new(Recorded::default());
    let (mut real, fakes, asked, quits) = offering(&folder, &error_box, Ok(true));
    bounty_board_i18n::choose(other);
    real.build()
        .expect("the start ends for the update, not with a failure");
    assert!(real.built().is_none(), "nothing was built");
    assert_eq!(fakes.feed.calls(), 1, "the feeds were asked at once");
    let asked = asked.lock().expect("not poisoned").clone();
    let [question] = asked.as_slice() else {
        panic!("asked once: {asked:?}")
    };
    assert!(
        question.starts_with(&bounty_board_i18n::t("startup.database_newer")),
        "in the system's language, the newer-data message first: {question}"
    );
    assert_eq!(
        fakes.installer.started().len(),
        1,
        "put in place and started"
    );
    assert_eq!(
        quits.try_recv(),
        Ok("an update to the version that wrote the data")
    );
    assert!(
        error_box.shown().is_empty(),
        "no newer-data box after the offer"
    );
}

#[test]
fn test_a_declined_update_ends_the_start_without_another_box() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (_scratch, folder) = scratch();
    newer_data(&folder);
    let error_box = Arc::new(Recorded::default());
    let (mut real, fakes, _asked, quits) = offering(&folder, &error_box, Ok(false));
    real.build().expect("the person said no");
    assert!(fakes.installer.started().is_empty() && fakes.downloader.calls().is_empty());
    assert_eq!(
        quits.try_recv(),
        Ok("the update to the version that wrote the data, declined")
    );
}

#[test]
fn test_an_update_that_fails_is_told_in_the_box() {
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (_scratch, folder) = scratch();
    newer_data(&folder);
    let error_box = Arc::new(Recorded::default());
    let (mut real, fakes, _asked, quits) = offering(&folder, &error_box, Ok(true));
    *fakes.installer.writable.lock().expect("not poisoned") = false;
    let failure = real.build().expect_err("not updated");
    assert!(
        failure.reason.starts_with("Bounty Board couldn't start: ")
            && failure
                .reason
                .ends_with("the update to a version that can read it failed"),
        "{failure:?}"
    );
    let told = failure.told.clone().expect("told");
    assert!(told.contains(OUT), "{told}");
    real.tell(&failure);
    assert_eq!(error_box.shown(), [told]);
    assert!(quits.try_recv().is_err(), "the start fails as before");
}

#[test]
fn test_with_no_update_to_offer_the_newer_data_box_is_shown() {
    // The reach of this computer only: the feeds answer nothing.
    let _alone = language_alone();
    let _spoken = Spoken::now();
    let (_scratch, folder) = scratch();
    newer_data(&folder);
    let future = b"{\"written by\": a format this version can't read";
    std::fs::write(folder.settings(), future).expect("a newer version's settings");
    let error_box = Arc::new(Recorded::default());
    let mut real = persons(&folder, nowhere(), &error_box);
    let failure = real.build().expect_err("refused");
    let told = bounty_board_i18n::t("startup.database_newer");
    assert_eq!(failure.told.as_deref(), Some(told.as_str()));
    real.tell(&failure);
    assert_eq!(error_box.shown(), [told]);
    assert_eq!(
        std::fs::read(folder.settings()).expect("still there"),
        future,
        "the updater never opened the newer version's settings file, which would have moved it aside"
    );
    let names: Vec<_> = std::fs::read_dir(folder.root())
        .expect("the data folder")
        .map(|entry| entry.expect("an entry").file_name())
        .filter(|name| name.to_string_lossy().starts_with("settings"))
        .collect();
    assert_eq!(names.len(), 1, "no copy set aside: {names:?}");
}
