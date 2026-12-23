/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:44:34.511403
+ Revised: 	2026/12/22 03:11:15.503585
*/

//! The scratch PC's switch: under it a run names no place of the user's (no `bounty_board` service, no real AppUserModelID
//! or its key), and without it the names are the user's own.

use crate::start::APP_ID_KEY;
use bounty_board_core::APP_USER_MODEL_ID;
use bounty_board_core::SCRATCH_PC_ENV;
use std::{ffi::OsString, sync::Arc};

use super::super::{
    Names, Variables,
    scratch::{self, registry_base},
};

/// The run's environment with only `pairs` in it.
fn environment(pairs: &[(&str, &str)]) -> Variables {
    let pairs: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
        .collect();
    Arc::new(move |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    })
}

#[test]
fn test_under_the_switch_the_run_names_no_real_place() {
    let names = Names::scratch("run-7");
    assert_ne!(names.service, bounty_board_vault::SERVICE);
    assert_eq!(names.service, "bounty_board-test-run-7");
    assert_ne!(names.app_id, APP_USER_MODEL_ID);
    assert_eq!(names.app_id, "com.breren.BountyBoard.test");
    assert!(
        !names.app_id_root.starts_with(APP_ID_KEY),
        "{}",
        names.app_id_root
    );
    assert!(
        names
            .app_id_root
            .starts_with(&format!(r"{}\HKCU\", registry_base("run-7"))),
        "{}",
        names.app_id_root
    );
}

#[test]
fn test_without_the_switch_the_names_are_the_users_own() {
    let names = Names::real();
    assert_eq!(names.service, bounty_board_vault::SERVICE);
    assert_eq!(names.app_id, APP_USER_MODEL_ID);
    assert_eq!(names.app_id_root, APP_ID_KEY);
}

#[test]
fn test_the_switch_is_read_only_when_it_is_set() {
    assert_eq!(scratch::switched(&environment(&[])), None);
    let set = environment(&[(SCRATCH_PC_ENV, "run-7")]);
    assert_eq!(scratch::switched(&set).as_deref(), Some("run-7"));
}

#[test]
fn test_a_set_but_odd_switch_still_isolates() {
    let empty = environment(&[(SCRATCH_PC_ENV, "")]);
    assert_eq!(scratch::switched(&empty).as_deref(), Some("unnamed"));
    let climbing = environment(&[(SCRATCH_PC_ENV, r"..\..\Run")]);
    let run = scratch::switched(&climbing).expect("set");
    assert!(!run.contains('\\') && !run.contains('.'), "{run}");
    let long = scratch::sanitise(&"x".repeat(200));
    assert_eq!(long.len(), 64);
}

#[test]
fn test_the_run_name_keeps_letters_digits_dash_and_underscore() {
    assert_eq!(scratch::sanitise("a-B_9"), "a-B_9");
    assert_eq!(scratch::sanitise("../x"), "___x");
}

#[cfg(windows)]
#[test]
fn test_the_system_reach_is_the_scratch_one_under_the_switch() {
    use crate::composition::Reach;
    let scratch_reach = Reach::on_system(environment(&[(SCRATCH_PC_ENV, "run-8")]));
    assert_eq!(scratch_reach.names, Names::scratch("run-8"));
    let real_reach = Reach::on_system(environment(&[]));
    assert_eq!(real_reach.names, Names::real());
}

/// The reach's registry is the scratch PC's: a value seeded on the scratch PC's own registry reads back through the
/// reach, so a reach that named the user's registry would not find it. Nothing is written through the reach.
#[cfg(windows)]
#[test]
fn test_the_system_reach_reads_the_scratch_registry_only() {
    use crate::composition::Reach;
    use bounty_board_windows::{
        ScratchPc,
        autostart::{RUN_KEY, VALUE_NAME},
        registry::{RegKey, Registry, WinRegistry},
    };
    let pc = ScratchPc::new();
    let reach = Reach::on_system(environment(&[(SCRATCH_PC_ENV, pc.run())]));
    WinRegistry::scratch(&pc.registry_base())
        .write(
            RegKey::user(RUN_KEY),
            VALUE_NAME,
            "seeded on the scratch PC",
        )
        .expect("the scratch PC's logon key is there");
    assert_eq!(
        reach
            .registry
            .read(RegKey::user(RUN_KEY), VALUE_NAME)
            .expect("read through the reach"),
        "seeded on the scratch PC"
    );
}
