/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:54:47.030993
+ Revised: 	2026/12/23 00:03:29.526834
*/

//! A scratch PC's registry is its own: dropping the scratch PC deletes the tree its registry base names, and nothing
//! else, so no test leaves a key behind.

use crate::{
    ScratchPc,
    registry::{Hive, RegKey, Registry, ScratchKey, WinRegistry, is_missing},
};

#[test]
fn test_a_scratch_pc_deletes_its_registry_when_dropped() {
    let base = {
        let pc = ScratchPc::new();
        let made = ScratchKey {
            base: pc.registry_base(),
        };
        made.create(Hive::CurrentUser, "Run")
            .expect("the scratch key is made");
        // Forgotten, so that only the scratch PC's own drop deletes what the test made under the base.
        std::mem::forget(made);
        WinRegistry::scratch(&pc.registry_base())
            .write(RegKey::user("Run"), "BountyBoard", "C:\\app.exe")
            .expect("the value is written");
        pc.registry_base()
    };
    let gone = WinRegistry::new()
        .subkeys(RegKey::user(&base))
        .expect_err("the scratch PC's registry is deleted");
    assert!(is_missing(&gone), "{gone}");
}

#[test]
fn unit_the_real_registry_writes_a_number_as_a_dword_the_installer_reads() {
    use crate::installed::{UNINSTALL_KEY, record_version};
    let pc = ScratchPc::new();
    let made = ScratchKey {
        base: pc.registry_base(),
    };
    made.create(Hive::CurrentUser, UNINSTALL_KEY)
        .expect("the scratch uninstall key is made");
    std::mem::forget(made);
    let registry = WinRegistry::scratch(&pc.registry_base());
    let entry = RegKey::user(UNINSTALL_KEY);
    registry
        .write(entry, "InstallLocation", r"C:\Apps\Bounty Board")
        .unwrap();
    let app = std::path::Path::new(r"C:\Apps\Bounty Board\app");
    assert!(record_version(&registry, UNINSTALL_KEY, app, "1.12.0"));
    assert_eq!(registry.read(entry, "DisplayVersion").unwrap(), "1.12.0");
    let number = registry
        .read(entry, "MinorVersion")
        .expect_err("a number is no text value");
    assert!(
        !is_missing(&number),
        "MinorVersion is there, as a DWORD: {number}"
    );
}

#[test]
fn unit_every_scratch_pc_has_a_name_of_its_own_under_which_its_places_are_named() {
    let (first, second) = (ScratchPc::new(), ScratchPc::default());
    assert_ne!(first.run(), second.run(), "no two runs share a name");
    for pc in [&first, &second] {
        assert!(
            pc.registry_base().ends_with(&format!(r"\{}", pc.run())),
            "{}",
            pc.registry_base()
        );
        assert!(pc.service().ends_with(pc.run()), "{}", pc.service());
        assert_ne!(pc.service(), "bounty_board", "never the app's own service");
    }
}
