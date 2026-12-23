/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:45.044890
+ Revised: 	2026/12/15 15:10:45.044890
*/

//! The licence wired to this crate's store and crypto, against the in-memory Clavren: activated on one run,
//! still licensed on the next, from the DPAPI-protected file.

use crate::crypto::Ed25519Crypto;
use crate::store::FileLicenceStore;
use bounty_board_licence::testing::{KEY, LicenceWorld, licence_config};
use bounty_board_licence::{Licence, LicencePorts};
use std::{path::Path, sync::Arc};

fn licence(world: &LicenceWorld, path: &Path) -> Licence {
    let crypto = Ed25519Crypto::trusting(&[(world.server.kid(), &world.server.public_key())])
        .expect("a key");
    let store = FileLicenceStore::for_windows(path.to_path_buf(), "bounty-board").expect("Windows");
    let ports = LicencePorts {
        store: Arc::new(store),
        crypto: Arc::new(crypto),
        ..world.ports()
    };
    Licence::new(licence_config(), ports)
}

#[test]
fn lifecycle_a_licence_activated_here_is_licensed_on_the_next_start() {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let path = folder.path().join("licence.dat");
    let world = LicenceWorld::new();
    assert!(
        licence(&world, &path)
            .activate(KEY)
            .expect("saved")
            .licensed()
    );
    let next_start = licence(&world, &path);
    assert!(next_start.status().licensed());
    assert!(next_start.check().expect("decided").licensed());
}
