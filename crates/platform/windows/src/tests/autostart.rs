/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.799957
+ Revised: 	2026/12/21 01:08:48.797829
*/

//! Start at logon on the Run key (`tests/adapters/windows/test_windows.py`, the autostart cases): enabled only
//! while the entry starts this app as it is now, the command split by Windows into the program and
//! `--minimized` whatever the install path, and a 0.x copy's entry carried over.

use super::fakes::MemoryRegistry;
use crate::{
    autostart::{
        MINIMIZED_OPTION, RUN_KEY, RegistryAutostart, VALUE_NAME, is_legacy_entry, launch_command,
    },
    registry::RegKey,
};
use bounty_board_settings::Autostart;
use std::path::{Path, PathBuf};

fn run_key() -> RegKey<'static> {
    RegKey::user(RUN_KEY)
}

/// A registry with the (empty) Run key, as every Windows has it.
fn registry() -> std::sync::Arc<MemoryRegistry> {
    let registry = MemoryRegistry::new();
    registry.key(run_key());
    registry
}

#[test]
fn test_autostart_enable_disable() {
    let registry = registry();
    let auto = RegistryAutostart::new(registry.clone(), "\"app.exe\" --minimized");
    assert!(!auto.is_enabled().unwrap());
    auto.enable().unwrap();
    assert_eq!(
        registry.value(run_key(), VALUE_NAME).as_deref(),
        Some("\"app.exe\" --minimized")
    );
    assert!(auto.is_enabled().unwrap());
    auto.disable().unwrap();
    assert!(!auto.is_enabled().unwrap());
    auto.disable().unwrap(); // already gone: no error
}

#[test]
fn test_autostart_stale_command_is_not_enabled() {
    let registry = registry();
    registry.set(run_key(), VALUE_NAME, "\"old.exe\" --minimized");
    assert!(
        !RegistryAutostart::new(registry, "\"new.exe\" --minimized")
            .is_enabled()
            .unwrap()
    );
}

#[test]
fn unit_a_run_key_that_cant_be_read_is_an_error_not_off() {
    let registry = registry();
    registry
        .broken
        .lock()
        .unwrap()
        .push(crate::registry::Hive::CurrentUser);
    let auto = RegistryAutostart::new(registry, "\"app.exe\" --minimized");
    assert!(auto.is_enabled().is_err());
    assert!(auto.disable().is_err());
    assert!(auto.carry_over(Path::new(r"C:\x")).is_err());
}

#[test]
fn test_launch_command_runs_minimized_module() {
    let command = launch_command(Path::new(r"C:\Apps\Bounty Board\bounty-board.exe"));
    assert!(command.ends_with(MINIMIZED_OPTION), "{command}");
    assert!(
        command.starts_with("\"C:\\Apps\\Bounty Board\\bounty-board.exe\" "),
        "{command}"
    );
}

/// `command` split the way Windows splits it for the program it starts.
#[cfg(windows)]
fn command_line_args(command: &str) -> Vec<String> {
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};
    let wide: Vec<u16> = command.encode_utf16().chain(Some(0)).collect();
    let mut count = 0;
    // SAFETY: the command is NUL-ended; the array Windows returns is read within its count, then freed.
    unsafe {
        let argv = CommandLineToArgvW(wide.as_ptr(), &mut count);
        let args = (0..count as usize)
            .map(|index| {
                let arg = *argv.add(index);
                let length = (0..).take_while(|&at| *arg.add(at) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(arg, length))
            })
            .collect();
        LocalFree(argv.cast());
        args
    }
}

#[cfg(windows)]
#[test]
fn test_start_at_logon_when_packaged_starts_the_executable_minimized_without_arguments() {
    // A space in the folder, as under Program Files: Windows still hands the program its own path whole.
    let program =
        PathBuf::from(r"C:\Users\ana\AppData\Local\Programs\Bounty Board\app\bounty-board.exe");
    let args = command_line_args(&launch_command(&program));
    assert_eq!(
        args,
        [program.display().to_string(), MINIMIZED_OPTION.to_owned()]
    );
}

#[cfg(windows)]
#[test]
fn test_start_at_logon_survives_an_apostrophe_in_the_install_path() {
    // The 0.x launcher's string ended early at an apostrophe (a user named O'Brien): a failed start at every logon.
    let program = PathBuf::from(r"C:\Users\O'Brien\Bounty Board\bounty-board.exe");
    let args = command_line_args(&launch_command(&program));
    assert_eq!(
        args,
        [program.display().to_string(), MINIMIZED_OPTION.to_owned()]
    );
}

#[test]
fn test_the_start_at_logon_command_keeps_its_saved_shape_for_ordinary_paths() {
    // An entry the 0.x app saved for the same program (run from source: the quoted program, then --minimized)
    // still counts as on.
    let program = Path::new(r"C:\Apps\bounty-board.exe");
    assert_eq!(
        launch_command(program),
        "\"C:\\Apps\\bounty-board.exe\" --minimized"
    );
    let registry = registry();
    registry.set(
        run_key(),
        VALUE_NAME,
        "\"C:\\Apps\\bounty-board.exe\" --minimized",
    );
    assert!(
        RegistryAutostart::new(registry, launch_command(program))
            .is_enabled()
            .unwrap()
    );
}

#[cfg(windows)]
#[test]
fn test_registry_autostart_uses_the_real_registry_unless_given_one() {
    // Only wired: the user's Run key is never read here.
    let auto = RegistryAutostart::system().unwrap();
    assert_eq!(
        auto.command(),
        launch_command(&std::env::current_exe().unwrap())
    );
}

/// What a 0.x copy built by Flet saved for the app in `folder` (`adapters/windows/autostart.py`).
fn legacy(folder: &Path) -> String {
    let host = folder.join("bounty-board.exe").display().to_string();
    let literal = if host.contains('\'') {
        format!("'{}'", host.replace('\\', "\\\\").replace('\'', "\\'"))
    } else {
        format!("r'{host}'")
    };
    let code = format!(
        "import os,subprocess;os.environ['BOUNTY_BOARD_MINIMIZED']='1';subprocess.Popen([{literal}])"
    );
    format!("\"{}\" -c \"{code}\"", folder.join("pythonw.exe").display())
}

#[test]
fn regression_a_0x_entry_for_this_app_is_carried_over_to_its_command() {
    // After the bridge update the 0.x entry's pythonw.exe is gone: start at logon would start nothing.
    for folder in [
        r"C:\Apps\Bounty Board\app",
        r"C:\Users\O'Brien\Bounty Board\app",
    ] {
        let folder = Path::new(folder);
        let registry = registry();
        registry.set(run_key(), VALUE_NAME, &legacy(folder));
        let auto = RegistryAutostart::new(
            registry.clone(),
            launch_command(&folder.join("bounty-board.exe")),
        );
        assert!(is_legacy_entry(&legacy(folder), folder));
        assert!(!auto.is_enabled().unwrap());
        assert!(auto.carry_over(folder).unwrap());
        assert!(auto.is_enabled().unwrap());
        assert!(!auto.carry_over(folder).unwrap(), "only once");
    }
}

#[test]
fn unit_other_entries_are_never_carried_over() {
    let folder = Path::new(r"C:\Apps\Bounty Board\app");
    let elsewhere = legacy(Path::new(r"D:\Other copy"));
    for saved in [
        None,
        Some(elsewhere.as_str()),
        Some("\"other.exe\" --minimized"),
    ] {
        let registry = registry();
        if let Some(saved) = saved {
            registry.set(run_key(), VALUE_NAME, saved);
        }
        let auto = RegistryAutostart::new(
            registry.clone(),
            launch_command(&folder.join("bounty-board.exe")),
        );
        assert!(!auto.carry_over(folder).unwrap(), "{saved:?}");
        assert_eq!(registry.value(run_key(), VALUE_NAME).as_deref(), saved);
    }
}

#[cfg(windows)]
#[test]
fn lifecycle_the_real_registry_enables_and_disables_on_a_scratch_key() {
    use crate::registry::{Hive, ScratchKey};
    let scratch = ScratchKey::new("autostart");
    scratch.create(Hive::CurrentUser, RUN_KEY).unwrap();
    let auto = RegistryAutostart::new(
        std::sync::Arc::new(scratch.registry()),
        "\"app.exe\" --minimized",
    );
    assert!(!auto.is_enabled().unwrap());
    auto.enable().unwrap();
    assert!(auto.is_enabled().unwrap());
    auto.disable().unwrap();
    assert!(!auto.is_enabled().unwrap());
    auto.disable().unwrap();
}

#[cfg(windows)]
#[test]
fn regression_scratch_keys_made_and_dropped_side_by_side_never_fail() {
    use crate::registry::{Hive, ScratchKey};
    let workers: Vec<_> = (0..8)
        .map(|worker| {
            std::thread::spawn(move || {
                for round in 0..100 {
                    let scratch = ScratchKey::new(&format!("race-{worker}-{round}"));
                    scratch
                        .create(Hive::CurrentUser, RUN_KEY)
                        .unwrap_or_else(|error| panic!("worker {worker}, round {round}: {error}"));
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
}
