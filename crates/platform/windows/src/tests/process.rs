/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.297786
+ Revised: 	2026/12/16 01:03:14.049432
*/

//! Starting another program: its own arguments, folder, environment and flags, detached.

use crate::process::{
    CREATE_NO_WINDOW, DETACHED_PROCESS, Launch, Spawner, SystemSpawner, command_line,
    environment_block,
};
use std::{
    fs,
    io::{self, Read},
    os::windows::io::AsRawHandle,
    path::Path,
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Waits up to 20 s for `path` to hold `text`.
fn wait_for(path: &Path, text: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while fs::read_to_string(path).map_or(true, |found| !found.contains(text)) {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[test]
fn unit_a_launch_shows_its_arguments_and_environment() {
    let mut launch = Launch::new(r"C:\x\app.exe", ["--one", "two words"], CREATE_NO_WINDOW);
    assert_eq!(launch.argv(), [r"C:\x\app.exe", "--one", "two words"]);
    assert_eq!(launch.env_value("A"), None);
    launch.env = Some(vec![("A".to_owned(), "1".to_owned())]);
    assert_eq!(launch.env_value("A"), Some("1"));
}

#[test]
fn lifecycle_the_system_starts_the_program_in_its_folder_with_its_environment() {
    let folder = tempfile::tempdir().unwrap();
    let launch = Launch {
        cwd: Some(folder.path().to_path_buf()),
        env: Some(vec![
            (
                "SystemRoot".to_owned(),
                std::env::var("SystemRoot").unwrap(),
            ),
            ("MARK".to_owned(), "started".to_owned()),
        ]),
        ..Launch::new("cmd", ["/c", "echo %MARK%> out.txt"], CREATE_NO_WINDOW)
    };
    SystemSpawner.spawn(&launch).unwrap();
    let out = folder.path().join("out.txt");
    assert!(wait_for(&out, "started"));
    assert_eq!(fs::read_to_string(&out).unwrap().trim(), "started");
}

#[test]
fn regression_the_started_program_gets_no_handle_of_this_one() {
    // The Python app started the browser, the update helper and each version with close_fds=True; Rust's own
    // Command lets the program inherit every inheritable handle. Here the write end of a pipe is inheritable while
    // a program starts: the pipe reads to its end at once, while the program still runs, only if it got none.
    let folder = tempfile::tempdir().unwrap();
    let (mut reader, writer) = io::pipe().unwrap();
    let launch = Launch {
        cwd: Some(folder.path().to_path_buf()),
        ..Launch::new(
            "cmd",
            ["/c", "ping -n 6 127.0.0.1 >nul & echo ended> out.txt"],
            CREATE_NO_WINDOW,
        )
    };
    let handle = writer.as_raw_handle();
    // SAFETY: the pipe's own handle, open for the whole call.
    let marked = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    let started = SystemSpawner.spawn(&launch);
    // SAFETY: as above; inheritable no longer, so no other test's program can take it.
    let cleared = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    assert!(
        marked != 0 && cleared != 0,
        "{}",
        io::Error::last_os_error()
    );
    started.unwrap();
    drop(writer);
    let mut read = Vec::new();
    reader.read_to_end(&mut read).unwrap();
    let out = folder.path().join("out.txt");
    let ended_first = out.exists();
    assert!(wait_for(&out, "ended"), "the program never ended");
    assert!(
        !ended_first,
        "the pipe stayed open until the program ended: it got the handle"
    );
    assert!(read.is_empty());
}

#[test]
fn unit_a_detached_program_with_an_empty_environment_starts() {
    let folder = tempfile::tempdir().unwrap();
    let launch = Launch {
        cwd: Some(folder.path().to_path_buf()),
        env: Some(Vec::new()),
        ..Launch::new(
            r"C:\Windows\System32\cmd.exe",
            ["/c", "echo bare> out.txt"],
            DETACHED_PROCESS,
        )
    };
    SystemSpawner.spawn(&launch).unwrap();
    assert!(wait_for(&folder.path().join("out.txt"), "bare"));
}

#[test]
fn unit_a_zero_in_the_command_folder_or_environment_is_refused_as_python_refuses_it() {
    let base = Launch::new("cmd", ["/c", "rem"], CREATE_NO_WINDOW);
    let in_args = Launch::new("cmd", ["a\0b"], CREATE_NO_WINDOW);
    let in_cwd = Launch {
        cwd: Some("a\0b".into()),
        ..base.clone()
    };
    let in_key = Launch {
        env: Some(vec![("a\0".to_owned(), "x".to_owned())]),
        ..base.clone()
    };
    let in_value = Launch {
        env: Some(vec![("a".to_owned(), "x\0".to_owned())]),
        ..base.clone()
    };
    for launch in [in_args, in_cwd, in_key, in_value] {
        let error = SystemSpawner.spawn(&launch).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{launch:?}");
        assert_eq!(error.to_string(), "embedded null character");
    }
    let bad_name = Launch {
        env: Some(vec![("a=b".to_owned(), "x".to_owned())]),
        ..base
    };
    let error = SystemSpawner.spawn(&bad_name).unwrap_err();
    assert_eq!(error.to_string(), "illegal environment variable name");
}

#[test]
fn unit_the_environment_block_is_sorted_with_a_name_given_twice_holding_its_last_value() {
    // As Python 3.12's _winapi wrote it: `set` in the started program showed a=3, b=1 for {b: 1, A: 2, a: 3}.
    let env = [
        ("b", "1"),
        ("A", "2"),
        ("a", "3"),
        ("=C:", r"C:\"),
        ("_x", "4"),
    ]
    .map(|(key, value)| (key.to_owned(), value.to_owned()));
    assert_eq!(
        environment_block(&env).unwrap(),
        wide("=C:=C:\\\0a=3\0b=1\0_x=4\0\0")
    );
    assert_eq!(environment_block(&[]).unwrap(), [0, 0]);
}

#[test]
fn golden_command_lines_are_written_as_python_writes_them() {
    let golden: serde_json::Value =
        serde_json::from_str(include_str!("../../goldens/command_lines.json")).unwrap();
    let cases = golden.as_array().unwrap();
    assert!(cases.len() > 10);
    for case in cases {
        let argv: Vec<Vec<u16>> = case["argv"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arg| wide(arg.as_str().unwrap()))
            .collect();
        let line = case["line"].as_str().unwrap();
        assert_eq!(
            String::from_utf16(&command_line(&argv)).unwrap(),
            line,
            "{argv:?}"
        );
    }
}

#[test]
fn unit_a_program_that_isnt_there_is_windows_refusal() {
    let launch = Launch::new(r"C:\no\such\program.exe", Vec::<String>::new(), 0);
    assert!(SystemSpawner.spawn(&launch).is_err());
}
