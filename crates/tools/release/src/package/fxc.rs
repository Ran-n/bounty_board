/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:22.894570
+ Revised: 	2026/12/21 14:32:22.894570
*/

//! The HLSL compiler gpui's release build needs (`fxc.exe`, from the Windows SDK): gpui looks only at
//! `GPUI_FXC_PATH`, the `PATH` and one SDK version, so the build finds the newest one installed and names it.

use std::path::{Path, PathBuf};

/// The variable gpui's build script reads the compiler's path from.
pub const FXC_ENV: &str = "GPUI_FXC_PATH";
pub const FXC: &str = "fxc.exe";
/// What to do when there is none.
pub const GET_IT: &str = "install the Windows SDK (winget install Microsoft.WindowsSDK.10.0.26100)";

/// `fxc.exe`: the one `GPUI_FXC_PATH` names, else on the `PATH` (`which`), else the newest SDK's under
/// `Program Files (x86)\Windows Kits\10\bin` (`env` names that folder).
pub fn fxc_compiler(
    env: &dyn Fn(&str) -> Option<String>,
    which: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, String> {
    if let Some(named) = env(FXC_ENV).map(PathBuf::from) {
        if named.is_file() {
            return Ok(named);
        }
        return Err(format!(
            "{FXC_ENV} names {}, which isn't there",
            named.display()
        ));
    }
    if let Some(found) = which(FXC) {
        return Ok(found);
    }
    env("ProgramFiles(x86)")
        .and_then(|home| newest_sdk(&Path::new(&home).join("Windows Kits").join("10").join("bin")))
        .ok_or_else(|| format!("{FXC} not found: {GET_IT}"))
}

/// The `x64\fxc.exe` of the newest SDK version folder (`10.0.<build>.0`) under `bin`.
fn newest_sdk(bin: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(bin).ok()?;
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let build = sdk_build(&entry.file_name().to_string_lossy())?;
            let compiler = entry.path().join("x64").join(FXC);
            compiler.is_file().then_some((build, compiler))
        })
        .max_by_key(|(build, _)| *build)
        .map(|(_, compiler)| compiler)
}

/// The build number of an SDK folder's name, `10.0.<build>.0`.
fn sdk_build(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("10.0.")?;
    let (build, _) = rest.split_once('.')?;
    build.parse().ok()
}

/// The compiler as this process's environment finds it.
pub fn system_fxc() -> Result<PathBuf, String> {
    let path = std::env::var("PATH").ok();
    fxc_compiler(&|name| std::env::var(name).ok(), &|name| {
        super::inno::on_path(name, path.as_deref())
    })
}
