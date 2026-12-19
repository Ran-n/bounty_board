/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:52:27.883184
+ Revised: 	2026/12/15 20:52:27.883184
*/

//! Rules that hold for any input: the helper reads back exactly what a 0.x copy asked it, and this app's own
//! start-at-logon entry is never taken for a 0.x one.

use crate::{
    autostart::{is_legacy_entry, launch_command},
    update::{FinishArgs, helper_argv},
};
use proptest::prelude::*;
use std::path::{Path, PathBuf};

proptest! {
    #[test]
    fn property_the_helper_reads_back_what_it_was_asked(
        prepared in "[A-Za-z0-9 _.\\\\:-]{1,30}",
        target in "[A-Za-z0-9 _.\\\\:-]{1,30}",
        pid in any::<u32>(),
        version in "[A-Za-z0-9 _.+-]{0,12}",
    ) {
        let argv = helper_argv(Path::new(&prepared), Path::new(&target), pid, &version);
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        let expected = FinishArgs {
            source: PathBuf::from(&prepared),
            target: PathBuf::from(&target),
            wait_pid: pid,
            from_version: version.clone(),
        };
        prop_assert_eq!(FinishArgs::parse(&args), Some(expected));
    }

    #[test]
    fn property_this_apps_own_entry_is_never_a_legacy_one(folder in "[A-Za-z0-9 _.'\\\\:-]{1,30}") {
        let folder = Path::new(&folder);
        let command = launch_command(&folder.join("bounty-board.exe"));
        prop_assert!(!is_legacy_entry(&command, folder));
        prop_assert!(command.ends_with(" --minimized"));
    }
}
