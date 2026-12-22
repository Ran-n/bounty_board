/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:54:47.030993
+ Revised: 	2026/12/22 03:11:15.298391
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
