/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.635460
+ Revised: 	2026/12/21 15:07:45.670969
*/

//! Finding Inno Setup's compiler and the Windows SDK's shader compiler (`tests/test_build_windows.py`'s compiler
//! cases), and the command line's answers.

use super::{Checkout, fxc, iscc};
use crate::{
    assets::Trusted,
    bridge::BridgeVerifier,
    package::{
        build::{Build, Tools},
        cli::{USAGE, World, absolute, dist_option, report, run},
        fxc::fxc_compiler,
        inno::{inno_compiler, on_path, system_compiler},
        system::{Ran, Run, Step, SystemRun, failed},
    },
};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

fn file(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"MZ").unwrap();
    path.to_path_buf()
}

fn env_of(pairs: &[(&str, &Path)]) -> impl Fn(&str) -> Option<String> + use<> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, path)| ((*key).to_owned(), path.display().to_string()))
        .collect();
    move |name| map.get(name).cloned()
}

#[test]
fn test_the_compiler_on_the_path_is_used() {
    let folder = tempfile::tempdir().unwrap();
    let found = inno_compiler(&|_| None, &|name| Some(folder.path().join(name))).unwrap();
    assert_eq!(found, folder.path().join("ISCC.exe"));
    let compiler = file(&folder.path().join("bin").join("ISCC.exe"));
    let path =
        std::env::join_paths([folder.path().join("nothing"), folder.path().join("bin")]).unwrap();
    assert_eq!(on_path("ISCC.exe", path.to_str()), Some(compiler));
    assert_eq!(on_path("ISCC.exe", None), None);
}

#[test]
fn test_the_compiler_is_found_where_inno_setup_installs_itself() {
    for (variable, below) in [
        ("LOCALAPPDATA", "Programs/Inno Setup 6"),
        ("ProgramFiles(x86)", "Inno Setup 6"),
        ("ProgramFiles", "Inno Setup 6"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let compiler = file(&folder.path().join(below).join("ISCC.exe"));
        let nothing = folder.path().join("nothing here");
        let env = env_of(&[("LOCALAPPDATA", &nothing), (variable, folder.path())]);
        assert_eq!(
            inno_compiler(&env, &|_| None).unwrap(),
            compiler,
            "{variable}"
        );
    }
}

#[test]
fn test_no_compiler_anywhere_says_how_to_get_one() {
    let folder = tempfile::tempdir().unwrap();
    let error = inno_compiler(&env_of(&[("LOCALAPPDATA", folder.path())]), &|_| None).unwrap_err();
    assert_eq!(
        error,
        "ISCC.exe not found: install Inno Setup 6 (winget install JRSoftware.InnoSetup)"
    );
}

#[test]
fn unit_the_compiler_lookup_reads_this_processs_environment() {
    let path = std::env::var("PATH").ok();
    let by_hand = inno_compiler(&|name| std::env::var(name).ok(), &|name| {
        on_path(name, path.as_deref())
    });
    assert_eq!(system_compiler(), by_hand);
}

#[test]
fn unit_the_shader_compiler_gpui_is_told_of_is_used() {
    let folder = tempfile::tempdir().unwrap();
    let named = file(&folder.path().join("fxc.exe"));
    assert_eq!(
        fxc_compiler(&env_of(&[("GPUI_FXC_PATH", &named)]), &|_| None).unwrap(),
        named
    );
    let gone = folder.path().join("gone.exe");
    let error = fxc_compiler(&env_of(&[("GPUI_FXC_PATH", &gone)]), &|_| None).unwrap_err();
    assert_eq!(
        error,
        format!("GPUI_FXC_PATH names {}, which isn't there", gone.display())
    );
    let on_path = folder.path().join("path-fxc.exe");
    assert_eq!(
        fxc_compiler(&|_| None, &|_| Some(on_path.clone())).unwrap(),
        on_path
    );
}

#[test]
fn unit_the_newest_sdks_shader_compiler_is_found() {
    let folder = tempfile::tempdir().unwrap();
    let bin = folder.path().join("Windows Kits").join("10").join("bin");
    file(&bin.join("10.0.17134.0").join("x64").join("fxc.exe"));
    let newest = file(&bin.join("10.0.22000.0").join("x64").join("fxc.exe"));
    fs::create_dir_all(bin.join("10.0.26100.0").join("x64")).unwrap();
    fs::create_dir_all(bin.join("x64")).unwrap();
    fs::create_dir_all(bin.join("10.0.oops")).unwrap();
    let env = env_of(&[("ProgramFiles(x86)", folder.path())]);
    assert_eq!(
        fxc_compiler(&env, &|_| None).unwrap(),
        newest,
        "the newest version that has one"
    );
}

#[test]
fn unit_no_shader_compiler_says_how_to_get_one() {
    let folder = tempfile::tempdir().unwrap();
    let expected = "fxc.exe not found: install the Windows SDK (winget install Microsoft.WindowsSDK.10.0.26100)";
    assert_eq!(
        fxc_compiler(&env_of(&[("ProgramFiles(x86)", folder.path())]), &|_| None).unwrap_err(),
        expected
    );
    assert_eq!(fxc_compiler(&|_| None, &|_| None).unwrap_err(), expected);
}

fn world<'a>(
    build: &'a dyn Fn(&Build<'_>) -> Result<Vec<PathBuf>, String>,
    environ: &'a dyn Fn(&str) -> Option<String>,
    bridge: &'a BridgeVerifier,
) -> World<'a> {
    World {
        build,
        run: &SystemRun,
        tools: Tools {
            iscc: &iscc,
            fxc: &fxc,
        },
        environ,
        trusted: Trusted {
            release: &[],
            bridge,
        },
    }
}

#[test]
fn test_main_reports_a_failed_step() {
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let failing = |_: &Build<'_>| Err("cargo failed (exit code 101)".to_owned());
    let answer = run(&["build"], &world(&failing, &|_| None, &bridge));
    assert_eq!(
        answer.unwrap_err(),
        "build failed: cargo failed (exit code 101)"
    );
}

#[test]
fn test_main_names_what_it_built() {
    let folder = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for (name, bytes) in [
        ("bounty-board-1.2.3-windows.zip", "zip"),
        ("bounty-board-1.2.3-windows.zip.sig", "sig"),
        ("bounty-board-1.2.3-windows-x86_64-setup.exe", "setup"),
        ("bounty-board-1.2.3-windows-x86_64-setup.exe.minisig", "sig"),
    ] {
        let path = folder.path().join(name);
        fs::write(&path, bytes).unwrap();
        files.push(path);
    }
    let text = report("built", &files);
    assert!(
        text.contains("built bounty-board-1.2.3-windows.zip (3 bytes)"),
        "{text}"
    );
    assert!(
        text.contains("built bounty-board-1.2.3-windows-x86_64-setup.exe (5 bytes)"),
        "{text}"
    );
    assert!(
        text.contains("built bounty-board-1.2.3-windows.zip.sig (3 bytes)"),
        "{text}"
    );
    assert!(
        text.ends_with(
            "4 files built, 2 signed: each signature checks out with the keys built into the app"
        ),
        "{text}"
    );
    let unsigned = report("built", &files[..1]);
    assert!(unsigned.ends_with("1 files built, 0 signed: sign them with `bounty-board-package sign` on the maintainer's machine before publishing"));
    let gone = report("built", &[folder.path().join("gone")]);
    assert!(
        gone.starts_with("built gone (its size couldn't be read: "),
        "{gone}"
    );
}

#[test]
fn unit_the_command_line_takes_each_step_and_its_options() {
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let record = |build: &Build<'_>| {
        asked.borrow_mut().push((
            build.mode,
            build.layout.binaries.clone(),
            build.layout.dist.clone(),
        ));
        Ok(Vec::new())
    };
    let environ = |name: &str| (name == "CARGO_TARGET_DIR").then(|| "C:/target".to_owned());
    let world = world(&record, &environ, &bridge);
    assert!(run(&["build"], &world).is_ok());
    assert!(run(&["build", "--no-build", "--dist", "C:/out"], &world).is_ok());
    let asked = asked.borrow();
    assert_eq!(asked[0].0, crate::package::build::Mode::Full);
    assert_eq!(asked[0].1, Path::new("C:/target").join("release"));
    assert_eq!(
        asked[1],
        (
            crate::package::build::Mode::PackOnly,
            Path::new("C:/target").join("release"),
            PathBuf::from("C:/out")
        )
    );
    for wrong in [
        &[][..],
        &["build", "--dist"],
        &["build", "--fast"],
        &["sign", "--dist"],
        &["check", "--signed", "x"],
        &["notes"],
        &["publish"],
    ] {
        assert_eq!(run(wrong, &world), Err(USAGE.to_owned()), "{wrong:?}");
    }
}

#[test]
fn unit_check_and_sign_read_the_folder_asked_for() {
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let unused = |_: &Build<'_>| Ok(Vec::new());
    let world = world(&unused, &|_| None, &bridge);
    let folder = tempfile::tempdir().unwrap();
    let dist = folder.path().display().to_string();
    assert!(
        run(&["check", "--dist", &dist], &world)
            .unwrap_err()
            .contains("lacks")
    );
    assert!(
        run(&["check", "--signed", "--dist", &dist], &world)
            .unwrap_err()
            .contains("lacks")
    );
    assert!(
        run(&["sign", "--dist", &dist], &world)
            .unwrap_err()
            .starts_with("signing failed: BOUNTY_BOARD_MINISIGN_KEY is not set")
    );
}

#[test]
fn unit_a_real_program_is_run_and_its_answer_kept() {
    let checkout = Checkout::new();
    let step = Step {
        program: PathBuf::from("cmd.exe"),
        args: vec!["/c".to_owned(), "echo kept&& exit 3".to_owned()],
        cwd: checkout.layout.root.clone(),
        env: std::env::vars_os().collect(),
        output: crate::package::system::Output::Kept,
    };
    let ran = SystemRun.run(&step);
    assert_eq!(
        failed(&step, &ran),
        Some("cmd.exe failed (exit code 3)".to_owned())
    );
    let ran = ran.unwrap();
    assert_eq!(ran.stdout.trim(), "kept");
    let shown = Step {
        output: crate::package::system::Output::Shown,
        args: vec!["/c".to_owned(), "exit 0".to_owned()],
        ..step.clone()
    };
    assert!(SystemRun.run(&shown).unwrap().succeeded());
    let missing = Step {
        program: checkout.layout.root.join("no such program.exe"),
        ..step
    };
    let refused: io::Result<Ran> = SystemRun.run(&missing);
    assert!(
        failed(&missing, &refused)
            .unwrap()
            .starts_with("no such program.exe couldn't be started")
    );
}

#[test]
fn unit_the_real_environment_is_searched_for_the_shader_compiler_too() {
    let path = std::env::var("PATH").ok();
    let by_hand = fxc_compiler(&|name| std::env::var(name).ok(), &|name| {
        on_path(name, path.as_deref())
    });
    assert_eq!(crate::package::fxc::system_fxc(), by_hand);
}

#[test]
fn unit_the_steps_without_options_use_the_checkouts_own_files() {
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let unused = |_: &Build<'_>| Ok(Vec::new());
    let world = world(&unused, &|_| None, &bridge);
    let error = run(&["notes", "v0.0.0"], &world).unwrap_err();
    assert!(error.starts_with("the tag v0.0.0 doesn't match"), "{error}");
    let checkout = crate::package::build::checkout();
    assert_eq!(dist_option(&[]), Ok(checkout.join("dist")));
}

#[test]
fn regression_a_relative_folder_is_read_from_the_working_folder() {
    // Inno Setup reads a relative output folder from its script's folder, so `--dist dist` wrote the setup to
    // installer\dist and the build said it wasn't written.
    let here = std::env::current_dir().unwrap();
    assert_eq!(dist_option(&["--dist", "dist"]), Ok(here.join("dist")));
    assert_eq!(absolute("out").unwrap(), here.join("out"));
    assert!(
        absolute("")
            .unwrap_err()
            .starts_with(" isn't a folder name")
    );
    let bridge = BridgeVerifier::new(&[]).unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let record = |build: &Build<'_>| {
        asked
            .borrow_mut()
            .push((build.layout.binaries.clone(), build.layout.dist.clone()));
        Ok(Vec::new())
    };
    let environ = |name: &str| (name == "CARGO_TARGET_DIR").then(|| "target".to_owned());
    assert!(
        run(
            &["build", "--dist", "dist"],
            &world(&record, &environ, &bridge)
        )
        .is_ok()
    );
    assert_eq!(
        asked.borrow()[0],
        (here.join("target").join("release"), here.join("dist"))
    );
    let empty = |name: &str| (name == "CARGO_TARGET_DIR").then(String::new);
    assert!(
        run(&["build"], &world(&record, &empty, &bridge))
            .unwrap_err()
            .contains("isn't a folder name")
    );
}
