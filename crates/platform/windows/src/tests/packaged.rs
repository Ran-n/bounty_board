/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.205329
+ Revised: 	2026/12/16 01:03:14.083735
*/

//! How this copy was built and started (`tests/adapters/windows/test_packaged.py`, `tests/adapters/
//! test_app_version.py`, and the self-launch cases of `test_windows.py`): the release build's program, the
//! compiled-in version, a program's version resource, and the start flags read once and taken out.

use crate::{
    packaged::{
        FileVersion, MINIMIZED_ENV, Packaged, SystemVersionApi, UPDATED_ENV, VersionApi,
        WAIT_PID_ENV, app_version, file_version, file_version_with, python_launcher,
        started_minimized, updated_from, waits_for,
    },
    self_launch::app_argv,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::names::{RELEASE_TARGET_ENV, TARGET};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
use tracing::Level;

fn set_env(name: &str, value: &str) {
    // SAFETY: the tests that touch these variables hold ENVIRONMENT; nothing else reads them.
    unsafe { std::env::set_var(name, value) };
}

fn host_in(folder: &Path) -> PathBuf {
    let host = folder.join("bounty-board.exe");
    std::fs::write(&host, b"").unwrap();
    host
}

/// A program with a version resource: Windows' own Notepad.
fn system_program() -> PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    Path::new(&root).join("System32").join("notepad.exe")
}

#[test]
fn test_from_source_there_is_no_host_executable() {
    assert_eq!(
        Packaged::new(None, Some(std::env::current_exe().unwrap())).host_executable(),
        None
    );
    assert_eq!(Packaged::new(None, None).app_folder(), None);
}

#[test]
fn test_the_executable_beside_the_bundled_python_is_the_host() {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    let packaged = Packaged::new(Some(TARGET), Some(host.clone()));
    assert_eq!(packaged.host_executable(), Some(host.clone()));
    assert_eq!(packaged.app_folder(), Some(folder.path().to_path_buf()));
    assert_eq!(python_launcher(&host), folder.path().join("pythonw.exe"));
}

#[test]
fn test_a_release_build_finds_its_own_program_as_the_host() {
    // Python's host_executable() with no folder looks beside its own interpreter; a release build here is its own
    // program, found by Packaged::detect() once it knows it is one.
    let _one = super::fakes::locked(&super::fakes::ENVIRONMENT);
    set_env(RELEASE_TARGET_ENV, TARGET);
    let detected = Packaged::detect();
    // SAFETY: as in set_env.
    unsafe { std::env::remove_var(RELEASE_TARGET_ENV) };
    let program = std::env::current_exe().unwrap();
    assert_eq!(detected.host_executable(), Some(program.clone()));
    assert_eq!(
        detected.app_folder(),
        program.parent().map(Path::to_path_buf)
    );
    assert_eq!(
        Packaged::detect().host_executable(),
        None,
        "a build from source has none"
    );
}

#[test]
fn test_a_folder_named_like_the_executable_is_not_one() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("bounty-board.exe")).unwrap();
    let packaged = Packaged::new(Some(TARGET), Some(folder.path().join("bounty-board.exe")));
    assert_eq!(packaged.host_executable(), None);
}

#[test]
fn test_the_installed_version_comes_first() {
    // The compiled-in version is the one every part reads, whatever program sits beside it.
    assert_eq!(app_version(), env!("CARGO_PKG_VERSION"));
    let detected = Packaged::detect();
    assert_eq!(
        detected.program(),
        Some(std::env::current_exe().unwrap().as_path())
    );
}

#[test]
fn regression_without_metadata_the_built_executable_gives_the_version() {
    // The packaged 0.16.0 told the licence server and its log it was version "unknown": a compiled-in version can't
    // be missing.
    assert_ne!(app_version(), "unknown");
    assert!(
        app_version().starts_with(|first: char| first.is_ascii_digit()),
        "{}",
        app_version()
    );
}

#[test]
fn test_the_version_is_the_one_in_pyproject() {
    let manifest = include_str!("../../../../../Cargo.toml");
    let declared = manifest
        .lines()
        .skip_while(|line| line.trim() != "[workspace.package]")
        .find_map(|line| line.strip_prefix("version = "))
        .unwrap();
    assert_eq!(format!("\"{}\"", app_version()), declared.trim());
}

#[test]
fn test_a_file_version_is_three_numbers() {
    let version = file_version(&system_program()).unwrap();
    let parts: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().unwrap())
        .collect();
    assert_eq!(parts.len(), 3, "{version}");
    assert!(
        parts[0] >= 6,
        "Windows' own programs are version 6 or later: {version}"
    );
    // Tied to a known value, as Python ties python.exe's to its own version: what .NET reads from the same file.
    // A process without a Windows 10 manifest (this test binary; python.exe and the app have one) is told 6.2 for
    // Windows' own files, as GetVersionEx tells it: the build number stays the real one.
    let shown = version_as_windows_shows_it(&system_program());
    let (major_minor, build) = shown.rsplit_once('.').unwrap();
    let told = if major_minor == "10.0" {
        "6.2"
    } else {
        major_minor
    };
    assert!(
        version == shown || version == format!("{told}.{build}"),
        "{version} is not {shown}"
    );
}

/// The file version of `program` (major.minor.build) as PowerShell's `VersionInfo` reads it, another reader than
/// the one under test.
fn version_as_windows_shows_it(program: &Path) -> String {
    let script = "$v = (Get-Item -LiteralPath $env:BOUNTY_BOARD_TEST_PROGRAM).VersionInfo; \
        '{0}.{1}.{2}' -f $v.FileMajorPart, $v.FileMinorPart, $v.FileBuildPart";
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("BOUNTY_BOARD_TEST_PROGRAM", program)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn test_a_file_without_a_version_resource_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let plain = folder.path().join("notes.txt");
    std::fs::write(&plain, "no resources here").unwrap();
    let (version, logs) = logs_at(Level::WARN, || file_version(&plain));
    assert_eq!(version, None);
    assert!(logs.contains("notes.txt has no version resource"), "{logs}");
}

/// The real calls, with the read or the query made to fail.
struct Failing {
    read: bool,
    query: bool,
}

impl VersionApi for Failing {
    fn size(&self, path: &Path) -> Result<u32, u32> {
        SystemVersionApi.size(path)
    }

    fn read(&self, path: &Path, data: &mut [u8]) -> bool {
        !self.read && SystemVersionApi.read(path, data)
    }

    fn fixed(&self, data: &[u8]) -> Option<FileVersion> {
        if self.query {
            None
        } else {
            SystemVersionApi.fixed(data)
        }
    }
}

#[test]
fn test_a_version_resource_that_cant_be_read_is_reported() {
    let api = Failing {
        read: true,
        query: false,
    };
    let (version, logs) = logs_at(Level::WARN, || file_version_with(&api, &system_program()));
    assert_eq!(version, None);
    assert!(
        logs.contains("could not read the version of notepad.exe"),
        "{logs}"
    );
}

#[test]
fn test_a_version_resource_without_fixed_information_is_reported() {
    let api = Failing {
        read: false,
        query: true,
    };
    let (version, logs) = logs_at(Level::WARN, || file_version_with(&api, &system_program()));
    assert_eq!(version, None);
    assert!(
        logs.contains("notepad.exe has no fixed version information"),
        "{logs}"
    );
}

#[test]
fn test_the_logon_flag_is_read_once_and_taken_out() {
    let _one = super::fakes::locked(&super::fakes::ENVIRONMENT);
    set_env(MINIMIZED_ENV, "1");
    assert!(started_minimized());
    assert!(!started_minimized());
    assert!(std::env::var(MINIMIZED_ENV).is_err());
}

#[test]
fn test_without_the_logon_flag_the_app_starts_shown() {
    let _one = super::fakes::locked(&super::fakes::ENVIRONMENT);
    // SAFETY: as in set_env.
    unsafe { std::env::remove_var(MINIMIZED_ENV) };
    assert!(!started_minimized());
    set_env(MINIMIZED_ENV, "0");
    assert!(!started_minimized());
    assert!(!started_minimized());
}

#[test]
fn unit_the_replaced_version_and_process_are_read_once() {
    let _one = super::fakes::locked(&super::fakes::ENVIRONMENT);
    set_env(UPDATED_ENV, "0.19.0");
    set_env(WAIT_PID_ENV, "\u{1c} 4242\u{3000}"); // white space as Python's str.strip() sees it
    assert_eq!(updated_from().as_deref(), Some("0.19.0"));
    assert_eq!(waits_for(), Some(4242));
    assert_eq!((updated_from(), waits_for()), (None, None));
    set_env(UPDATED_ENV, "");
    set_env(WAIT_PID_ENV, "not a pid");
    let ((version, pid), logs) = logs_at(Level::WARN, || (updated_from(), waits_for()));
    assert_eq!((version, pid), (None, None));
    assert!(logs.contains("is not a process id"), "{logs}");
}

#[test]
fn test_app_argv_from_source_runs_the_module() {
    let program = PathBuf::from(r"C:\src\target\debug\bounty-board.exe");
    let packaged = Packaged::new(None, Some(program.clone()));
    assert_eq!(
        app_argv(&packaged, &["--x"]),
        [program.into_os_string(), OsString::from("--x")]
    );
    let nowhere = Packaged::new(None, None);
    assert_eq!(
        app_argv(&nowhere, &[]),
        [OsString::from("bounty-board.exe")]
    );
}

#[test]
fn regression_app_argv_when_packaged_runs_the_shipped_interpreter() {
    // The built 0.x executable read `--tcg-plus-sign-in` as a Flet server's address: here the release build's own
    // program takes the options.
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    let packaged = Packaged::new(Some(TARGET), Some(host.clone()));
    assert_eq!(
        app_argv(&packaged, &["--x"]),
        [host.into_os_string(), OsString::from("--x")]
    );
}
