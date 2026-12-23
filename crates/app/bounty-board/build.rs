/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:01.858745
+ Revised: 	2026/12/21 14:32:25.000942
*/

//! Build script: on Windows, embeds the app's icon in the executable.
//!
//! gpui's Windows backend registers its window class with icon resource 1 of the running executable, which
//! Windows shows in the title bar, the taskbar, Alt+Tab and Explorer. `assets/icons/bounty-board.ico` holds the
//! Python app's drawn icon (`adapters/windows/icon.py`, every frame at its own size), written once.

use std::{env, error::Error};

const ICON: &str = "../../../assets/icons/bounty-board.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    let mut resource = winresource::WindowsResource::new();
    // gpui loads the icon by resource ID 1.
    resource.set_icon_with_id(ICON, "1");
    resource.set("ProductName", "Bounty Board");
    resource.set("CompanyName", "Breren");
    // What Task Manager and the file's properties call the program (the default is the crate's description), and
    // the installer's copyright line. The version fields are the crate's version, which winresource writes itself.
    resource.set("FileDescription", "Bounty Board");
    resource.set("LegalCopyright", "Copyright (C) 2026 Ran#");
    resource.compile()?;
    Ok(())
}
