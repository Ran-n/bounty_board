/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.641269
+ Revised: 	2026/12/23 08:43:47.573001
*/

//! The PC itself in a person's run: the pictures kept beside the database, start at logon, the browsers, the tray
//! icon, downloading and installing a new version, and Explorer.

use super::Ground;
use crate::composition::{Pictures, System};
use bounty_board_pictures::{HttpPictureFiles, HttpPictureReader};
use bounty_board_update::signature::release_keys;
use bounty_board_windows::{
    ExplorerFolders, RegistryAutostart, RegistryBrowsers, WindowsUpdateInstaller,
    autostart::launch_command, process::SystemSpawner, self_launch::app_argv, tray::SystemTray,
    update::SystemWorld,
};
use std::{path::PathBuf, sync::Arc};

/// The prizes' pictures, in the data folder.
pub const PRIZE_PICTURES: &str = "prize_pictures";
/// The products' pictures, in the data folder.
pub const PRODUCT_PICTURES: &str = "product_pictures";

/// The pictures kept beside the database, and the reader of those that aren't yet.
pub fn pictures(ground: &Ground<'_>) -> Pictures {
    let (root, client) = (ground.folder.root(), &ground.client);
    Pictures {
        prizes: Arc::new(HttpPictureFiles::new(
            root.join(PRIZE_PICTURES),
            client.clone(),
        )),
        products: Arc::new(
            HttpPictureFiles::new(root.join(PRODUCT_PICTURES), client.clone())
                .with_kind("product picture"),
        ),
        unsaved: Arc::new(HttpPictureReader::new(client.clone())),
    }
}

/// The program start at logon runs: the release build's, else the one running.
pub fn logon_program(ground: &Ground<'_>) -> PathBuf {
    let argv = app_argv(&ground.reach.packaged, &[]);
    argv.into_iter()
        .next()
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// The PC's parts, on the registry `ground` reaches.
pub fn system(ground: &Ground<'_>) -> System {
    let registry = ground.reach.registry.clone();
    let spawner = Arc::new(SystemSpawner);
    let world = SystemWorld::new(spawner.clone(), registry.clone());
    let downloader =
        bounty_board_releases::HttpDownloader::new(ground.client.clone(), release_keys());
    System {
        autostart: Arc::new(RegistryAutostart::new(
            registry.clone(),
            launch_command(&logon_program(ground)),
        )),
        browsers: Arc::new(RegistryBrowsers::new(registry, spawner)),
        tray: Arc::new(SystemTray::new()),
        downloader: Arc::new(downloader),
        installer: Arc::new(
            WindowsUpdateInstaller::new(ground.reach.packaged.clone(), Arc::new(world))
                .with_install_location(ground.reach.install_location()),
        ),
        folders: Arc::new(ExplorerFolders::system()),
    }
}
