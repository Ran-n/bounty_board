/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.553662
+ Revised: 	2026/12/21 14:16:45.553662
*/

//! How this computer and this copy are named to Clavren (`bootstrap/container.py`, `build_licence`).

use super::Variables;
use bounty_board_licence::{CHECK_INTERVAL, LicenceConfig};
use bounty_board_windows::app_version;
use std::ffi::OsString;

/// The product's code in Clavren.
pub const LICENCE_PRODUCT: &str = "bounty-board";
/// The licence's file in the data folder.
pub const LICENCE_FILE: &str = "licence.dat";
/// Windows' names of the processor, as Clavren names them.
const MACHINES: [(&str, &str); 4] = [
    ("amd64", "x86_64"),
    ("x86_64", "x86_64"),
    ("arm64", "aarch64"),
    ("aarch64", "aarch64"),
];

/// The platform as Clavren expects it: `windows-` and the processor (`AMD64` is `x86_64`), else what Windows calls it,
/// else `unknown`.
pub fn platform_name(machine: &str) -> String {
    let machine = machine.to_lowercase();
    let named = MACHINES
        .iter()
        .find(|(windows, _)| *windows == machine)
        .map_or(machine.as_str(), |(_, clavren)| clavren);
    let named = if named.is_empty() { "unknown" } else { named };
    format!("windows-{named}")
}

/// The computer's name as Windows gives it (`COMPUTERNAME`), else `computer`.
pub fn device_name(computer: Option<OsString>) -> String {
    computer
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "computer".to_owned())
}

/// The processor as Python's `platform.machine()` reads it on Windows: the native one under emulation, else the
/// process's.
fn machine(variables: &Variables) -> String {
    let named = |name: &str| variables(name).filter(|value| !value.is_empty());
    named("PROCESSOR_ARCHITEW6432")
        .or_else(|| named("PROCESSOR_ARCHITECTURE"))
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The licence's settings for this copy on this computer.
pub fn licence_config(variables: &Variables) -> LicenceConfig {
    LicenceConfig {
        product: LICENCE_PRODUCT.to_owned(),
        app_version: app_version().to_owned(),
        device_name: device_name(variables("COMPUTERNAME")),
        platform: platform_name(&machine(variables)),
        check_interval: CHECK_INTERVAL,
    }
}
