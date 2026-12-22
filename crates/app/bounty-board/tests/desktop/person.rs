/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.765982
+ Revised: 	2026/12/22 03:11:15.474801
*/

//! A person's run (no `--test-driver`), only as far as it ends before a window or the use cases: handing over to the
//! copy that runs, waiting for the version an update replaced, and a data folder it can't use. Each runs in a scratch
//! data folder and user profile, with every proxy variable pointing at 127.0.0.1:9, so nothing could reach the network
//! even if it went further; another copy is played by the test itself, with the 0.x protocol (`instance.lock` held,
//! `instance.port` naming where it listens).

#[path = "person/regression.rs"]
mod regression;

use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_ui_shared::harness::scratch;
use bounty_board_windows::ScratchPc;
use std::{
    fs::File,
    io::Read,
    net::{Ipv4Addr, TcpListener},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WAIT: Duration = Duration::from_secs(30);

/// The app as a person starts it, with `home` for its data folder and a profile of its own under it.
fn person(home: &Path, pc: &ScratchPc) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bounty-board"));
    let profile = home.join("profile");
    std::fs::create_dir_all(&profile).expect("a profile");
    command
        .env("BOUNTY_BOARD_HOME", home.join("data"))
        .env("LOCALAPPDATA", &profile)
        .env("APPDATA", &profile)
        .env_remove("BOUNTY_BOARD_TEST_WORLD")
        .env(SCRATCH_PC_ENV, pc.run())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    for proxy in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
        command.env(proxy, "http://127.0.0.1:9");
    }
    command
}

/// The copy that runs, played by the test: it holds the lock in `data` and hears second launches.
struct Running {
    _lock: File,
    heard: mpsc::Receiver<Vec<u8>>,
}

impl Running {
    fn in_folder(data: &Path) -> Self {
        std::fs::create_dir_all(data).expect("the data folder");
        let lock = File::create(data.join("instance.lock")).expect("the lock file");
        lock.try_lock().expect("the lock is free");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let port = listener.local_addr().expect("its address").port();
        std::fs::write(data.join("instance.port"), port.to_string()).expect("the port file");
        let (said, heard) = mpsc::channel();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut message = Vec::new();
                stream.read_to_end(&mut message).expect("read");
                said.send(message).expect("the test waits");
            }
        });
        Self { _lock: lock, heard }
    }
}

/// The run's log so far.
fn log(home: &Path) -> String {
    std::fs::read_to_string(home.join("data").join("logs").join("bounty_board.log"))
        .unwrap_or_default()
}

/// Wait for `child` to end; its output.
fn ended(child: Child) -> Output {
    let pid = child.id();
    let (done, output) = mpsc::channel();
    std::thread::spawn(move || done.send(child.wait_with_output()));
    let output = output
        .recv_timeout(WAIT)
        .unwrap_or_else(|_| panic!("process {pid} still runs"));
    output.expect("it ran")
}

#[test]
fn entry_point_a_second_person_run_hands_over_to_the_copy_that_runs() {
    let home = scratch();
    let pc = ScratchPc::new();
    let running = Running::in_folder(&home.path().join("data"));
    let output = ended(person(home.path(), &pc).spawn().expect("it starts"));
    assert!(output.status.success(), "{output:?}");
    let shown = running
        .heard
        .recv_timeout(WAIT)
        .expect("the copy that runs was asked");
    assert_eq!(shown, b"show\n");
    let log = log(home.path());
    assert!(
        log.contains("==== Bounty Board") && log.contains("another instance is already running"),
        "{log}"
    );
    assert!(!log.contains("Bounty Board started"), "{log}");
    assert_eq!(
        std::fs::read_dir(home.path().join("profile"))
            .expect("the profile")
            .count(),
        0
    );
}

/// The process an update replaced, still quitting: other tests start it and end it.
#[test]
#[ignore = "the old copy the update tests start"]
fn old_copy() {
    std::thread::sleep(WAIT);
}

/// The old copy, running until the test ends it.
fn old_copy_started() -> Child {
    let test = std::env::current_exe().expect("this test");
    Command::new(test)
        .args(["--exact", "person::old_copy", "--ignored", "--quiet"])
        .stdout(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .expect("the old copy starts")
}

/// Wait until the log in `home` holds `text`.
fn wait_for_log(home: &Path, text: &str) {
    let since = Instant::now();
    while !log(home).contains(text) {
        assert!(since.elapsed() < WAIT, "{}", log(home));
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn entry_point_after_an_update_the_new_version_waits_for_the_old_one_before_the_lock() {
    let home = scratch();
    let pc = ScratchPc::new();
    let running = Running::in_folder(&home.path().join("data"));
    let mut old = old_copy_started();
    let mut new = person(home.path(), &pc);
    new.env("BOUNTY_BOARD_WAIT_PID", old.id().to_string())
        .env("BOUNTY_BOARD_UPDATED_FROM", "0.19.0");
    let new = new.spawn().expect("the new version starts");
    let waiting = format!(
        "waiting for the version this update replaced (process {}) to quit",
        old.id()
    );
    wait_for_log(home.path(), &waiting);
    let early = running.heard.recv_timeout(Duration::from_secs(1));
    assert!(
        early.is_err(),
        "the lock was asked for while the old copy still ran"
    );
    old.kill().expect("the old copy ends");
    old.wait().expect("ended");
    let output = ended(new);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        running.heard.recv_timeout(WAIT).expect("then it asked"),
        b"show\n"
    );
    let log = log(home.path());
    let (waited, refused) = (
        log.find(&waiting),
        log.find("another instance is already running"),
    );
    assert!(waited < refused && refused.is_some(), "{log}");
}

#[test]
fn entry_point_a_person_run_on_a_folder_it_cannot_use_says_so_and_nothing_starts() {
    let home = scratch();
    let pc = ScratchPc::new();
    std::fs::write(home.path().join("data"), "a file where the folder would go")
        .expect("in the way");
    let output = ended(person(home.path(), &pc).spawn().expect("it starts"));
    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("Bounty Board can't start: its data folder can't be used ("),
        "{said}"
    );
    let left: Vec<_> = std::fs::read_dir(home.path())
        .expect("the scratch folder")
        .collect();
    assert_eq!(
        left.len(),
        2,
        "the profile and the file in the way: {left:?}"
    );
    assert_eq!(
        std::fs::read_dir(home.path().join("profile"))
            .expect("the profile")
            .count(),
        0
    );
}

/// `bounty-board.exe sign-in`, as only the app starts it: the web window's process, which takes no lock and opens no log
/// of the app's. Started without its settings on its input, it says so and ends with 2 before any window opens.
#[test]
fn entry_point_the_sign_in_argument_runs_only_the_web_windows_process() {
    for mode in ["sign-in", "read-page"] {
        let home = scratch();
        let pc = ScratchPc::new();
        let output = ended(
            person(home.path(), &pc)
                .arg(mode)
                .spawn()
                .expect("it starts"),
        );
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(
            said.contains("settings (no settings); only the app starts this window"),
            "{said}"
        );
        let data = home.path().join("data");
        assert!(
            !data.join("instance.lock").exists() && !data.join("logs").exists(),
            "{mode}"
        );
    }
}
