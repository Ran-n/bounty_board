/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:24.789887
+ Revised: 	2026/12/22 16:01:05.040074
*/

//! The bridge's `pythonw.exe` on a world that records every step (`tests/test_main.py`'s cases of
//! `--finish-update`): what it is asked, the swap it does, the code it ends with, and what it logs.

use super::{Asked, Helper, NOT_ASKED, Process};
use crate::{failure::Failure, paths::DataFolder};
use bounty_board_windows::{
    process::Launch,
    update::{FINISH_FLAG, UpdateWorld},
};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// Every step asked of the world, in words; `panics` makes the wait panic, as a bug in the helper would.
#[derive(Default)]
struct Recorder {
    steps: Mutex<Vec<String>>,
    launches: Mutex<Vec<Launch>>,
    panics: bool,
}

impl Recorder {
    fn note(&self, step: String) {
        self.steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(step);
    }

    fn launches(&self) -> Vec<Launch> {
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn steps(&self) -> Vec<String> {
        self.steps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl UpdateWorld for Recorder {
    fn wait(&self, pid: u32, _: Duration) -> bool {
        assert!(!self.panics, "a bug in the helper");
        self.note(format!("wait {pid}"));
        true
    }

    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.note(format!("start {}", launch.argv().join(" ")));
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(launch.clone());
        Ok(())
    }

    fn pause(&self, _: Duration) {}

    fn record(&self, folder: &Path, version: &str) {
        self.note(format!("record {} {version}", folder.display()));
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.note(format!("rename {} {}", from.display(), to.display()));
        Ok(())
    }

    fn copy_tree(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.note(format!("copy {} {}", from.display(), to.display()));
        Ok(())
    }

    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.copy_tree(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.note(format!("remove {}", path.display()));
        Ok(())
    }

    fn pid(&self) -> u32 {
        777
    }
}

/// A writer the tests read the log from.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}

/// The process setup, written down among the world's steps so their order shows.
struct Setup<'a>(&'a Recorder);

impl Process for Setup<'_> {
    fn open_log(&mut self, logs: &Path) -> Result<(), String> {
        self.0.note(format!("logging {}", logs.display()));
        Ok(())
    }

    fn install_crash_hooks(&mut self) {
        self.0.note("crash hooks".to_owned());
    }

    fn tell(&mut self, failure: &Failure) {
        self.0.note(format!("told {}", failure.reason));
    }
}

/// The two setup steps every run starts with, as [`Setup`] writes them down.
fn setup_steps(data: &DataFolder) -> [String; 2] {
    [
        format!("logging {}", data.logs().display()),
        "crash hooks".to_owned(),
    ]
}

/// The helper of `data` and `world`, started from `C:/apps/bb/app/pythonw.exe`, run with `args` and [`Setup`]
/// writing into `notes`.
fn run_helper(args: &[&str], data: &DataFolder, world: &dyn UpdateWorld, notes: &Recorder) -> i32 {
    let helper = Helper {
        data,
        world,
        program: &Ok(PathBuf::from("C:/apps/bb/app/pythonw.exe")),
    };
    helper.run(args, &mut Setup(notes))
}

/// `run` with `args`, its exit code and what it logged.
fn logged_run(args: &[&str], data: &DataFolder, world: &Recorder) -> (i32, String) {
    let log = Captured::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let code =
        tracing::subscriber::with_default(subscriber, || run_helper(args, data, world, world));
    (code, log.text())
}

fn finish_args<'a>(rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["-m", "bounty_board", FINISH_FLAG];
    args.extend_from_slice(rest);
    args
}

fn data() -> (tempfile::TempDir, DataFolder) {
    let folder = tempfile::tempdir().expect("a scratch folder");
    let data = DataFolder::at(folder.path().join("data")).expect("the data folder");
    (folder, data)
}

/// The 0.x helper's steps after the setup, in order: wait for the app, move it aside, copy the new version in, start
/// it, and only then record it (a start that failed puts the old folder back, whose record keeps its version).
fn assert_swapped(steps: &[String], source: &str, target: &Path) {
    assert_eq!(steps[0], "wait 4242");
    let previous = target.with_file_name("bb.previous");
    assert_eq!(
        steps[1],
        format!("rename {} {}", target.display(), previous.display())
    );
    assert_eq!(steps[2], format!("copy {source} {}", target.display()));
    let program = target.join("bounty-board.exe");
    assert!(
        steps[3].starts_with(&format!("start {}", program.display())),
        "{steps:?}"
    );
    assert_eq!(steps[4], format!("record {} 0.17.0", target.display()));
}

#[test]
fn test_the_finish_update_flag_logs_then_swaps_and_never_takes_the_lock() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let source = "C:/data/updates/0.17.0/app";
    let rest = [
        "--source",
        source,
        "--target",
        "C:/apps/bb",
        "--wait-pid",
        "4242",
    ];
    let mut args = finish_args(&rest);
    args.extend(["--from-version", "0.16.1"]);
    let (code, log) = logged_run(&args, &data, &world);
    assert_eq!(code, 0, "{log}");
    assert!(log.contains("update helper started (pid 777)"), "{log}");
    let target = PathBuf::from("C:/apps/bb");
    let steps = world.steps();
    assert_eq!(
        steps[..2],
        setup_steps(&data),
        "the log opens, then the crash hooks are set, before the swap: {steps:?}"
    );
    assert_swapped(&steps[2..], source, &target);
    let launches = world.launches();
    assert_eq!(launches[0].program, target.join("bounty-board.exe"));
    assert_eq!(
        launches[0].env_value("BOUNTY_BOARD_UPDATED_FROM"),
        Some("0.16.1")
    );
    assert!(
        !data.instance_lock().exists(),
        "the helper takes no instance lock"
    );
    assert!(
        !data.updates().join("result.json").exists(),
        "a finished update records no failure"
    );
}

#[test]
fn test_a_failed_swap_exits_with_its_code() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let rest = ["--source", "s", "--target", "t", "--wait-pid", "1"];
    // The new version can't be started from `t`: the old one is put back and the failure recorded.
    let failing = Failing(world);
    let log = Captured::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let code = tracing::subscriber::with_default(subscriber, || {
        run_helper(&finish_args(&rest), &data, &failing, &failing.0)
    });
    assert_eq!(code, 1, "{}", log.text());
    let recorded = std::fs::read_to_string(data.updates().join("result.json"))
        .expect("the failure is recorded");
    assert!(recorded.contains("\"ok\":false"), "{recorded}");
}

/// A world whose copy fails, as a full disk would.
struct Failing(Recorder);

impl UpdateWorld for Failing {
    fn wait(&self, pid: u32, timeout: Duration) -> bool {
        self.0.wait(pid, timeout)
    }

    fn spawn(&self, launch: &Launch) -> io::Result<()> {
        self.0.spawn(launch)
    }

    fn pause(&self, pause: Duration) {
        self.0.pause(pause);
    }

    fn record(&self, folder: &Path, version: &str) {
        self.0.record(folder, version);
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.rename(from, to)
    }

    fn copy_tree(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::other("the disk is full"))
    }

    fn copy_file(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.copy_tree(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.0.remove(path)
    }

    fn pid(&self) -> u32 {
        self.0.pid()
    }
}

#[test]
fn test_a_crash_in_the_update_helper_is_logged() {
    let (_folder, data) = data();
    let world = Recorder {
        panics: true,
        ..Recorder::default()
    };
    let rest = ["--source", "s", "--target", "t", "--wait-pid", "1"];
    let (code, log) = logged_run(&finish_args(&rest), &data, &world);
    assert_eq!(code, 1);
    assert!(
        log.contains("update helper failed: a bug in the helper"),
        "{log}"
    );
}

#[test]
fn unit_the_0x_start_at_logon_entry_starts_the_app_hidden_in_the_tray() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let code = "import os,subprocess;os.environ['BOUNTY_BOARD_MINIMIZED']='1';subprocess.Popen([r'C:\\apps\\bb\\app\\bounty-board.exe'])";
    let (exit, log) = logged_run(&["-c", code], &data, &world);
    assert_eq!(exit, 0, "{log}");
    let launches = world
        .launches
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(launches.len(), 1);
    assert_eq!(
        launches[0].argv(),
        [
            Path::new("C:/apps/bb/app")
                .join("bounty-board.exe")
                .display()
                .to_string(),
            "--minimized".to_owned()
        ]
    );
    assert_eq!(
        launches[0].cwd.as_deref(),
        Some(Path::new("C:/apps/bb/app"))
    );
}

#[test]
fn unit_anything_else_is_refused_and_logged() {
    let (_folder, data) = data();
    let world = Recorder::default();
    for args in [
        &[][..],
        &["-c", "print(1)"],
        &["-m", "bounty_board"],
        &["-m", "bounty_board", FINISH_FLAG, "--source", "s"],
    ] {
        let (code, log) = logged_run(args, &data, &world);
        assert_eq!(code, NOT_ASKED, "{args:?}");
        assert!(
            log.contains("only finishes an update from a 0.x copy"),
            "{log}"
        );
    }
    let setup = setup_steps(&data);
    assert!(
        world.steps().chunks(2).all(|steps| steps == setup),
        "nothing was touched but the setup: {:?}",
        world.steps()
    );
    assert_eq!(Asked::of(&["-c", "BOUNTY_BOARD_MINIMIZED"]), Asked::Logon);
}

#[test]
fn unit_a_crash_in_the_update_helper_comes_after_the_crash_hooks() {
    let (_folder, data) = data();
    let world = Recorder {
        panics: true,
        ..Recorder::default()
    };
    let rest = ["--source", "s", "--target", "t", "--wait-pid", "1"];
    let (code, _) = logged_run(&finish_args(&rest), &data, &world);
    assert_eq!(code, 1);
    assert_eq!(
        world.steps(),
        setup_steps(&data),
        "the hooks were set before the work that panicked"
    );
}

#[test]
fn unit_without_its_own_path_the_logon_entry_starts_the_app_in_the_working_folder() {
    let (_folder, data) = data();
    let world = Recorder::default();
    let log = Captured::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let helper = Helper {
        data: &data,
        world: &world,
        program: &Err(io::Error::other("no path")),
    };
    let code = tracing::subscriber::with_default(subscriber, || {
        helper.run(&["-c", "BOUNTY_BOARD_MINIMIZED"], &mut Setup(&world))
    });
    assert_eq!(code, 0, "{}", log.text());
    assert!(
        log.text()
            .contains("this program's own path is unknown (no path): using the working folder"),
        "{}",
        log.text()
    );
    assert_eq!(
        world.launches()[0].program,
        Path::new(".").join("bounty-board.exe")
    );
    let steps = world.steps();
    assert_eq!(
        steps[..2],
        setup_steps(&data),
        "the log was open to say so: {steps:?}"
    );
}

mod telling;
