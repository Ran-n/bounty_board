/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:13:18.721939
+ Revised: 	2026/12/24 23:33:13.148226
*/

//! Updating in a folder only an administrator can write: the helper, run without those rights on scratch files, takes
//! only a signed newer build and says why it refuses anything else; the app reads that, and starts the new version
//! itself.

use super::{
    fakes::{RecordingSpawner, locked},
    update_install::icacls,
    update_world::TestWorld,
};
use crate::{
    packaged::{Packaged, UPDATED_ENV, WAIT_PID_ENV},
    update::{
        SystemWorld, UpdateWorld, WindowsUpdateInstaller,
        elevated::{DONE, FAILED, REASON, REPLACE_FLAG, Replace, STAGED, run},
        previous_of,
        rights::run_and_wait,
    },
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::{
    UpdateInstaller, UpdateProblem,
    names::{Build, EXECUTABLE, TARGET},
    signature::{hashes::FileHasher, sign_release, test_keys},
};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};
use tracing::Level;

pub(super) const RUNNING: &str = "1.1.0";
pub(super) const NEW: &[u8] = b"MZ the new program";

/// The app in one folder and a proven download of `version` in `<updates>/<version>`.
pub(super) struct Scratch {
    pub root: tempfile::TempDir,
    pub download: PathBuf,
    pub keys: Vec<String>,
}

impl Scratch {
    fn new(version: &str) -> Self {
        Self::signed_as(version, version, Build::Portable)
    }

    /// A download kept as `folder`'s, its proof naming `version`'s `build`.
    fn signed_as(folder: &str, version: &str, build: Build) -> Self {
        Self::kept_as(EXECUTABLE, folder, version, build)
    }

    /// The same, the download kept under `kept_name`.
    pub fn kept_as(kept_name: &str, folder: &str, version: &str, build: Build) -> Self {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join(EXECUTABLE), b"MZ old").unwrap();
        let kept = root.path().join("updates").join(folder);
        fs::create_dir_all(&kept).unwrap();
        let download = kept.join(kept_name);
        fs::write(&download, NEW).unwrap();
        let mut hasher = FileHasher::default();
        hasher.update(NEW);
        let hashes = hasher.finish();
        let (secret, public) = test_keys();
        let name = build.asset(version, TARGET);
        let signature = sign_release(&secret, version, &name, &hashes).unwrap();
        fs::write(
            kept.join(format!("{kept_name}.b3")),
            format!("{}  {name}\n", hashes.checksum),
        )
        .unwrap();
        fs::write(kept.join(format!("{kept_name}.minisig")), signature).unwrap();
        Self {
            root,
            download,
            keys: vec![public],
        }
    }

    pub fn program(&self) -> PathBuf {
        self.root.path().join("app").join(EXECUTABLE)
    }

    /// Where the helper says why it failed: beside the program, where only an administrator can write.
    pub fn note(&self) -> PathBuf {
        self.program()
            .with_file_name(format!("{EXECUTABLE}{REASON}"))
    }

    /// The names in the user's folder, which the helper may never write or delete in.
    pub fn kept(&self) -> Vec<OsString> {
        names_in(self.download.parent().unwrap())
    }

    fn run(&self, arguments: &[&Path], world: &dyn UpdateWorld) -> u8 {
        let program = self.program();
        let job = Replace {
            program: &program,
            running: RUNNING,
            keys: &self.keys,
        };
        let arguments: Vec<OsString> = arguments.iter().map(|path| path.into()).collect();
        run(&job, &arguments, world)
    }

    /// The helper refuses `download`, saying `problem` in its note: nothing replaced, nothing left beside the program.
    fn assert_refused(&self, download: &Path, problem: UpdateProblem) {
        let kept = self.kept();
        assert_eq!(self.run(&[download], &quiet()), FAILED);
        self.assert_untouched();
        assert_eq!(self.kept(), kept, "nothing written in the user's folder");
        let said = fs::read_to_string(self.note()).unwrap();
        assert!(said.starts_with(&format!("{problem} ")), "{said}");
    }

    fn assert_untouched(&self) {
        let mut names = names_in(&self.root.path().join("app"));
        names.retain(|name| Some(name.as_os_str()) != self.note().file_name());
        assert_eq!(names, [EXECUTABLE], "only the old program");
        assert_eq!(fs::read(self.program()).unwrap(), b"MZ old");
    }

    /// The app's own updater, on `world`.
    fn installer(&self, world: Arc<TestWorld>) -> WindowsUpdateInstaller {
        WindowsUpdateInstaller::new(Packaged::new(Some(TARGET), Some(self.program())), world)
    }

    /// The app's update while its folder denies this user, as a protected one does.
    fn update_denied(
        &self,
        world: &Arc<TestWorld>,
    ) -> Result<(), bounty_board_update::UpdateError> {
        let app = self.root.path().join("app");
        let user = std::env::var("USERNAME").unwrap();
        icacls(&app, &["/deny", &format!("{user}:(W)")]);
        let done = self
            .installer(world.clone())
            .start(&self.download, &app, RUNNING);
        icacls(&app, &["/remove:d", &user]);
        done
    }
}

/// The names in `folder`, in order.
fn names_in(folder: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    names
}

pub(super) fn quiet() -> TestWorld {
    TestWorld::new(RecordingSpawner::new())
}

/// A world whose elevated run does `answer`.
pub(super) fn elevating(
    spawner: Arc<RecordingSpawner>,
    answer: impl Fn(&Path, &[OsString]) -> io::Result<u32> + Send + Sync + 'static,
) -> Arc<TestWorld> {
    let mut world = TestWorld::new(spawner);
    world.elevate = Some(Box::new(answer));
    Arc::new(world)
}

#[test]
fn test_the_helper_swaps_in_a_signed_newer_download() {
    let scratch = Scratch::new("1.2.0");
    let world = quiet();
    assert_eq!(scratch.run(&[&scratch.download], &world), DONE);
    assert_eq!(fs::read(scratch.program()).unwrap(), NEW);
    let previous = previous_of(&scratch.program());
    assert_eq!(fs::read(&previous).unwrap(), b"MZ old");
    assert_eq!(*locked(&world.at_restart), [previous], "Windows deletes it");
    assert!(!scratch.note().exists());
    assert!(
        world.spawner.starts().is_empty(),
        "never started as an administrator"
    );
    assert!(scratch.download.exists(), "the app cleans its own folder");
}

/// The swap would leave its entry under Installed apps, which only its setup writes, naming the old version.
#[test]
fn test_the_helper_never_swaps_the_program_of_a_copy_for_all_users() {
    let scratch = Scratch::new("1.2.0");
    let mut world = quiet();
    world.all_users = true;
    assert_eq!(scratch.run(&[&scratch.download], &world), FAILED);
    scratch.assert_untouched();
    let said = fs::read_to_string(scratch.note()).unwrap();
    assert!(said.contains("takes its setup"), "{said}");
}

#[test]
fn test_the_helper_replaces_what_earlier_updates_left() {
    let scratch = Scratch::new("1.2.0");
    let program = scratch.program();
    fs::write(previous_of(&program), b"MZ ancient").unwrap();
    fs::write(program.with_file_name("bounty-board.exe.new"), b"half").unwrap();
    assert_eq!(scratch.run(&[&scratch.download], &quiet()), DONE);
    assert_eq!(fs::read(&program).unwrap(), NEW);
    assert_eq!(fs::read(previous_of(&program)).unwrap(), b"MZ old");
    assert!(
        !program
            .with_file_name(format!("{EXECUTABLE}{STAGED}"))
            .exists()
    );
}

#[test]
fn test_the_helper_refuses_an_unsigned_or_changed_download() {
    let unsigned = Scratch::new("1.2.0");
    fs::remove_file(unsigned.download.with_file_name("bounty-board.exe.minisig")).unwrap();
    unsigned.assert_refused(&unsigned.download, UpdateProblem::Unsigned);

    let mut untrusted = Scratch::new("1.2.0");
    untrusted.keys = vec!["00".repeat(32)];
    untrusted.assert_refused(&untrusted.download, UpdateProblem::Unsigned);

    let changed = Scratch::new("1.2.0");
    fs::write(&changed.download, b"MZ someone else's").unwrap();
    changed.assert_refused(&changed.download, UpdateProblem::Damaged);
}

#[test]
fn test_the_helper_refuses_what_isnt_a_newer_versions_program() {
    for version in ["1.1.0", "1.0.0", "next"] {
        let scratch = Scratch::signed_as(version, "1.2.0", Build::Portable);
        scratch.assert_refused(&scratch.download, UpdateProblem::Unsigned);
    }
    // An older signed build in a folder that claims a newer version, and a setup under the program's name.
    let older = Scratch::signed_as("1.2.0", "1.0.0", Build::Portable);
    older.assert_refused(&older.download, UpdateProblem::Unsigned);
    let setup = Scratch::signed_as("1.2.0", "1.2.0", Build::Setup);
    setup.assert_refused(&setup.download, UpdateProblem::Unsigned);
}

#[test]
fn test_the_helper_refuses_another_name_a_folder_and_a_missing_file() {
    let scratch = Scratch::new("1.2.0");
    let renamed = scratch.download.with_file_name("other.exe");
    fs::copy(&scratch.download, &renamed).unwrap();
    scratch.assert_refused(&renamed, UpdateProblem::Unsigned);
    fs::remove_file(&scratch.download).unwrap();
    scratch.assert_refused(&scratch.download, UpdateProblem::Damaged);
    fs::create_dir(&scratch.download).unwrap();
    assert_eq!(scratch.run(&[&scratch.download], &quiet()), FAILED);
    scratch.assert_untouched();
}

#[test]
fn test_the_helper_refuses_a_linked_folder() {
    let scratch = Scratch::new("1.2.0");
    // A junction, which needs no rights: `<root>\linked\1.2.0` leads to the real folder.
    let link = scratch.root.path().join("linked").join("1.2.0");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&link)
        .arg(scratch.download.parent().unwrap())
        .output()
        .unwrap();
    assert!(made.status.success());
    scratch.assert_refused(&link.join(EXECUTABLE), UpdateProblem::Unsigned);
}

#[test]
fn test_the_helper_refuses_wrong_arguments() {
    let scratch = Scratch::new("1.2.0");
    let world = quiet();
    let (codes, logs) = logs_at(Level::ERROR, || {
        [
            scratch.run(&[], &world),
            scratch.run(&[&scratch.download, &scratch.download], &world),
            scratch.run(&[Path::new(EXECUTABLE)], &world),
        ]
    });
    assert!(!Path::new(&format!("{EXECUTABLE}{REASON}")).exists());
    assert_eq!(codes, [FAILED; 3]);
    assert!(logs.contains("takes one download"), "{logs}");
    scratch.assert_untouched();
}

#[test]
fn regression_the_helper_never_writes_its_note_over_what_it_cant_delete() {
    let scratch = Scratch::new("1.0.0");
    fs::write(scratch.note(), "someone's").unwrap();
    let holding = held(&scratch.note());
    let (code, logs) = logs_at(Level::ERROR, || scratch.run(&[&scratch.download], &quiet()));
    drop(holding);
    assert_eq!(code, FAILED);
    assert_eq!(fs::read_to_string(scratch.note()).unwrap(), "someone's");
    assert!(logs.contains("the reason could not be written"), "{logs}");
}

#[test]
fn test_the_helper_leaves_no_earlier_runs_reason() {
    let failing = Scratch::new("1.0.0");
    fs::write(failing.note(), "copy an earlier try's").unwrap();
    failing.assert_refused(&failing.download, UpdateProblem::Unsigned);
    let working = Scratch::new("1.2.0");
    fs::write(working.note(), "copy an earlier try's").unwrap();
    assert_eq!(working.run(&[&working.download], &quiet()), DONE);
    assert!(!working.note().exists());
}

#[test]
fn test_a_helper_that_cant_put_the_copy_in_place_puts_the_old_program_back() {
    let scratch = Scratch::new("1.2.0");
    let mut world = quiet();
    world.rename = Some(Box::new(|from, _, real| {
        if from.to_string_lossy().ends_with(STAGED) {
            return Err(io::Error::other("a virus scanner"));
        }
        real()
    }));
    assert_eq!(scratch.run(&[&scratch.download], &world), FAILED);
    scratch.assert_untouched();
    let said = fs::read_to_string(scratch.note()).unwrap();
    assert!(
        said.starts_with("copy ") && said.contains("a virus scanner"),
        "{said}"
    );
}

#[test]
fn test_the_helper_leaves_a_program_that_cant_be_moved() {
    let scratch = Scratch::new("1.2.0");
    let mut world = quiet();
    world.rename = Some(Box::new(|_, _, _| Err(io::Error::from_raw_os_error(32))));
    assert_eq!(scratch.run(&[&scratch.download], &world), FAILED);
    scratch.assert_untouched();
    assert!(
        fs::read_to_string(scratch.note())
            .unwrap()
            .starts_with("busy ")
    );
}

#[test]
fn test_a_copy_in_a_protected_folder_updates_through_the_helper_and_starts_without_its_rights() {
    let scratch = Scratch::new("1.2.0");
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = asked.clone();
    let world = elevating(RecordingSpawner::new(), move |program, arguments| {
        locked(&seen).push((program.to_path_buf(), arguments.to_vec()));
        Ok(0)
    });
    scratch.update_denied(&world).unwrap();
    assert_eq!(
        *locked(&asked),
        [(
            scratch.program(),
            vec![REPLACE_FLAG.into(), scratch.download.clone().into()]
        )]
    );
    let [start] = world.spawner.starts().try_into().unwrap();
    assert_eq!(start.argv(), [scratch.program().display().to_string()]);
    assert_eq!(start.env_value(UPDATED_ENV), Some(RUNNING));
    assert_eq!(start.env_value(WAIT_PID_ENV), Some("4242"));
    let app = scratch.root.path().join("app");
    assert_eq!(*locked(&world.recorded), [(app, "1.2.0".to_owned())]);
}

#[test]
fn test_a_no_at_the_prompt_is_no_permission() {
    let refusals = [
        io::Error::from_raw_os_error(1223),
        io::Error::other("a policy"),
    ];
    for refusal in refusals {
        let scratch = Scratch::new("1.2.0");
        let refusal = std::sync::Mutex::new(Some(refusal));
        let world = elevating(RecordingSpawner::new(), move |_, _| {
            Err(locked(&refusal).take().expect("asked once"))
        });
        let error = scratch.update_denied(&world).unwrap_err();
        assert_eq!(error.problem, UpdateProblem::NoPermission, "{error}");
        assert!(world.spawner.starts().is_empty());
        scratch.assert_untouched();
    }
}

#[test]
fn test_the_helpers_reason_is_told() {
    let long = format!("unsigned {}", "x".repeat(10_000));
    let cases = [
        (Some("busy moving it aside: in use"), 1, UpdateProblem::Busy),
        (Some(long.as_str()), 1, UpdateProblem::Unsigned),
        (Some("nonsense here"), 1, UpdateProblem::Copy),
        (Some("busy"), 1, UpdateProblem::Copy),
        (None, 1, UpdateProblem::Copy),
        // One that crashed: the note is an earlier run's.
        (Some("busy an earlier try's"), 101, UpdateProblem::Copy),
    ];
    for (said, code, problem) in cases {
        let scratch = Scratch::new("1.2.0");
        // Written first: this user may not once the folder denies them.
        if let Some(said) = said {
            fs::write(scratch.note(), said).unwrap();
        }
        let world = elevating(RecordingSpawner::new(), move |_, _| Ok(code));
        let error = scratch.update_denied(&world).unwrap_err();
        assert_eq!(error.problem, problem, "{error}");
        assert!(error.detail.len() <= 4096, "read no further than a note");
        assert!(world.spawner.starts().is_empty() && locked(&world.recorded).is_empty());
    }
}

#[test]
fn test_a_new_version_in_place_that_wont_start_says_to_open_it_again() {
    let scratch = Scratch::new("1.2.0");
    let world = elevating(
        RecordingSpawner::failing(io::ErrorKind::NotFound),
        |_, _| Ok(0),
    );
    let error = scratch.update_denied(&world).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Reopen, "{error}");
}

#[test]
fn regression_a_path_with_a_nul_is_refused_not_cut_there() {
    let root = tempfile::tempdir().unwrap();
    let world = SystemWorld::new(RecordingSpawner::new(), super::fakes::MemoryRegistry::new());
    // As an administrator, Windows took what comes before the NUL: another file.
    let missing = root.path().join("no such folder").join("x\0y");
    assert!(world.delete_at_restart(&missing).is_err());
}

/// The shell's call the prompt goes through, with the verb that never asks.
#[test]
fn unit_a_program_the_shell_runs_is_waited_for_and_its_code_read() {
    let system = std::env::var("SystemRoot").unwrap();
    let shell = Path::new(&system).join(r"System32\cmd.exe");
    let arguments = ["/c", "exit", "3"].map(OsString::from);
    assert_eq!(run_and_wait("open", &shell, &arguments).unwrap(), 3);
    let gone = tempfile::tempdir().unwrap().path().join("gone.exe");
    assert!(run_and_wait("open", &gone, &[]).is_err());
}

/// Opens `path` as a program that lets nobody else at it, a virus scanner's way.
fn held(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = fs::OpenOptions::new();
    options.read(true).share_mode(0).open(path).unwrap()
}

#[test]
fn test_the_helper_changes_nothing_while_a_file_it_must_write_over_is_held() {
    for (staged, said) in [(true, "copy "), (false, "busy ")] {
        let scratch = Scratch::new("1.2.0");
        let program = scratch.program();
        let left = if staged {
            program.with_file_name(format!("{EXECUTABLE}{STAGED}"))
        } else {
            previous_of(&program)
        };
        fs::write(&left, b"MZ left").unwrap();
        let holding = held(&left);
        assert_eq!(scratch.run(&[&scratch.download], &quiet()), FAILED);
        drop(holding);
        assert_eq!(fs::read(&program).unwrap(), b"MZ old");
        let reason = fs::read_to_string(scratch.note()).unwrap();
        assert!(reason.starts_with(said), "{reason}");
    }
}

#[test]
fn test_an_old_program_windows_wont_delete_later_is_logged_and_the_update_stands() {
    let scratch = Scratch::new("1.2.0");
    let mut world = quiet();
    world.keeps_at_restart = true;
    let (code, logs) = logs_at(Level::ERROR, || scratch.run(&[&scratch.download], &world));
    assert_eq!(code, DONE);
    assert!(
        logs.contains("stays until an administrator deletes it"),
        "{logs}"
    );
    assert_eq!(fs::read(scratch.program()).unwrap(), NEW);
}
