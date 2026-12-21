/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.374563
+ Revised: 	2026/12/21 15:07:45.528519
*/

//! The build's steps, in order, and the files it writes (`tests/test_build_windows.py`).

use super::{Checkout, FXC, ISCC, LICENCE, Programs, as_built, build_of, fxc, iscc, names, ok};
use crate::package::{
    CARGO_BUILD, KEY_ENVS,
    build::{Build, Mode, Tools, build},
    system::{Ran, child_env},
};
use bounty_board_update::names::{
    TARGET, asset_name, bridge_zip_name, current_version, installer_name,
};
use std::{ffi::OsString, fs, io, io::Read, path::PathBuf};

fn version() -> &'static str {
    current_version()
}

fn built_names() -> Vec<String> {
    let v = version();
    let (portable, setup, zip) = (
        asset_name(v, TARGET),
        installer_name(v, TARGET),
        bridge_zip_name(v),
    );
    [portable, setup, zip]
        .into_iter()
        .flat_map(|name| [name.clone(), format!("{name}.b3")])
        .collect()
}

fn zip_entries(archive: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive).expect("the zip")).expect("a zip");
    let mut entries = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).expect("an entry");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("its bytes");
        entries.push((entry.name().expect("a name").into_owned(), bytes));
    }
    entries.sort();
    entries
}

fn program(step: &crate::package::system::Step) -> String {
    step.program
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn unit_the_version_is_cargos() {
    let manifest =
        fs::read_to_string(crate::package::build::checkout().join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains(&format!("\nversion = \"{}\"\n", version())),
        "the workspace's own version"
    );
}

#[test]
fn unit_the_zip_holds_the_build_and_the_launcher_with_a_b3sum_checksum() {
    let checkout = Checkout::new().with_programs();
    let programs = Programs::new();
    let built = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap();
    let archive = checkout.layout.dist.join(bridge_zip_name(version()));
    assert!(built.contains(&archive));
    let entries = zip_entries(&archive);
    let shown: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        shown,
        ["LICENSE", "bounty-board.exe", "pythonw.exe"],
        "all at the top, as a 0.x copy unpacks it"
    );
    assert_eq!(entries[1].1, b"MZ the app");
    assert_eq!(
        entries[2].1, b"MZ the helper",
        "the helper a 0.x copy starts is the build's own"
    );
    let checksum =
        fs::read(archive.with_file_name(format!("{}.b3", bridge_zip_name(version())))).unwrap();
    let digest = blake3::hash(&fs::read(&archive).unwrap()).to_hex();
    assert_eq!(
        checksum,
        format!("{digest}  {}\n", bridge_zip_name(version())).into_bytes()
    );
}

#[test]
fn unit_a_build_runs_cargo_checks_the_version_packs_and_compiles_last() {
    let checkout = Checkout::new();
    let programs = Programs::new();
    let built = build(&build_of(&checkout, Mode::Full, &programs)).unwrap();
    let steps = programs.steps();
    assert_eq!(
        steps.iter().map(program).collect::<Vec<_>>(),
        ["cargo", "bounty-board.exe", "ISCC.exe"]
    );
    assert_eq!(steps[0].args, CARGO_BUILD.map(str::to_owned).to_vec());
    assert_eq!(steps[0].cwd, checkout.layout.root);
    let value = |name: &str| {
        steps[0]
            .env
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(
        value("BOUNTY_BOARD_RELEASE_TARGET"),
        Some(OsString::from("windows-x86_64")),
        "a release, never a build from source"
    );
    assert_eq!(
        value("GPUI_FXC_PATH"),
        Some(OsString::from(PathBuf::from(FXC).display().to_string()))
    );
    assert_eq!(steps[1].args, ["--version"]);
    assert_eq!(names(&built), built_names());
    let portable = fs::read(checkout.layout.dist.join(asset_name(version(), TARGET))).unwrap();
    assert_eq!(
        portable, b"MZ the app",
        "the portable download is the release program itself"
    );
    let setup = fs::read(checkout.layout.dist.join(installer_name(version(), TARGET))).unwrap();
    assert_eq!(setup, format!("setup {}", version()).into_bytes());
}

#[test]
fn regression_a_tool_that_isnt_installed_is_a_failed_build_not_a_traceback() {
    let checkout = Checkout::new();
    let programs = Programs::answering(|_| {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The system cannot find the file specified",
        ))
    });
    let error = build(&build_of(&checkout, Mode::Full, &programs)).unwrap_err();
    assert_eq!(
        error,
        "cargo couldn't be started: The system cannot find the file specified"
    );
}

#[test]
fn unit_a_failed_step_names_its_code() {
    let checkout = Checkout::new();
    let programs = Programs::answering(|_| {
        Ok(Ran {
            code: Some(101),
            stdout: String::new(),
        })
    });
    assert_eq!(
        build(&build_of(&checkout, Mode::Full, &programs)).unwrap_err(),
        "cargo failed (exit code 101)"
    );
    let stopped = Programs::answering(|_| {
        Ok(Ran {
            code: None,
            stdout: String::new(),
        })
    });
    assert_eq!(
        build(&build_of(&checkout, Mode::Full, &stopped)).unwrap_err(),
        "cargo was stopped before it finished"
    );
}

#[test]
fn unit_a_missing_compiler_stops_the_build_before_cargo_runs() {
    let checkout = Checkout::new();
    let programs = Programs::new();
    let missing = || {
        Err(
            "ISCC.exe not found: install Inno Setup 6 (winget install JRSoftware.InnoSetup)"
                .to_owned(),
        )
    };
    let asked = Build {
        tools: Tools {
            iscc: &missing,
            fxc: &fxc,
        },
        ..build_of(&checkout, Mode::Full, &programs)
    };
    assert!(build(&asked).unwrap_err().starts_with("ISCC.exe not found"));
    assert!(programs.steps().is_empty() && !checkout.layout.dist.exists());
}

#[test]
fn unit_a_missing_shader_compiler_stops_the_build_before_cargo_runs() {
    let checkout = Checkout::new();
    let programs = Programs::new();
    let missing = || Err("fxc.exe not found".to_owned());
    let asked = Build {
        tools: Tools {
            iscc: &iscc,
            fxc: &missing,
        },
        ..build_of(&checkout, Mode::Full, &programs)
    };
    assert_eq!(build(&asked).unwrap_err(), "fxc.exe not found");
    assert!(programs.steps().is_empty());
}

#[test]
fn unit_no_build_packs_the_build_already_there_without_cargo() {
    let checkout = Checkout::new().with_programs();
    let programs = Programs::new();
    let built = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap();
    assert_eq!(
        programs.steps().iter().map(program).collect::<Vec<_>>(),
        ["bounty-board.exe", "ISCC.exe"]
    );
    assert_eq!(names(&built), built_names());
}

#[test]
fn unit_a_build_without_the_helper_is_refused() {
    let checkout = Checkout::new().with_programs();
    fs::remove_file(checkout.layout.binaries.join("pythonw.exe")).unwrap();
    let programs = Programs::new();
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(
        error.ends_with("pythonw.exe not found: the release build did not finish"),
        "{error}"
    );
    let checkout = Checkout::new();
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(
        error.ends_with("bounty-board.exe not found: the release build did not finish"),
        "{error}"
    );
}

#[test]
fn regression_a_stale_program_that_answers_another_version_is_refused() {
    let checkout = Checkout::new().with_programs();
    let programs = Programs::answering(|_| {
        Ok(Ran {
            code: Some(0),
            stdout: "Bounty Board 0.0.1\n".to_owned(),
        })
    });
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(
        error.contains("answers \"Bounty Board 0.0.1\" to --version"),
        "{error}"
    );
    assert!(!checkout.layout.dist.exists(), "nothing is packed");
}

#[test]
fn unit_the_compiler_gets_the_binary_the_icon_the_version_and_the_setups_name() {
    let checkout = Checkout::new().with_programs();
    let programs = Programs::new();
    build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap();
    let steps = programs.steps();
    let compile = steps.last().unwrap();
    let root = &checkout.layout.root;
    let setup = installer_name(version(), TARGET);
    let numeric = version().split(['-', '+']).next().unwrap();
    assert_eq!(compile.program, PathBuf::from(ISCC));
    assert_eq!(
        compile.args,
        [
            "/Q".to_owned(),
            format!("/DAppVersion={}", version()),
            format!("/DAppNumericVersion={numeric}"),
            format!(
                "/DAppBinary={}",
                checkout.layout.binaries.join("bounty-board.exe").display()
            ),
            format!(
                "/DIconFile={}",
                root.join("assets")
                    .join("icons")
                    .join("bounty-board.ico")
                    .display()
            ),
            format!("/DOutputName={}", setup.strip_suffix(".exe").unwrap()),
            format!("/O{}", checkout.layout.dist.display()),
            root.join("installer")
                .join("bounty-board.iss")
                .display()
                .to_string(),
        ]
    );
    assert_eq!(&compile.cwd, root);
    assert!(
        fs::read_dir(&checkout.layout.binaries).unwrap().count() == 2,
        "nothing is added to the release folder"
    );
}

#[test]
fn unit_a_compile_that_writes_no_setup_is_a_failed_build_and_ships_no_old_one() {
    let checkout = Checkout::new().with_programs();
    let stale = checkout.layout.dist.join(installer_name(version(), TARGET));
    fs::create_dir_all(&checkout.layout.dist).unwrap();
    fs::write(&stale, b"from an earlier build").unwrap();
    let programs = Programs::answering(|step| {
        if step.args.first().is_some_and(|a| a == "/Q") {
            ok()
        } else {
            as_built(step)
        }
    });
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(error.starts_with("Inno Setup did not write"), "{error}");
    assert!(!stale.exists());
}

#[test]
fn unit_no_build_step_gets_the_signing_key_in_its_environment() {
    let vars = [
        ("PATH", "C:/bin"),
        ("BOUNTY_BOARD_MINISIGN_KEY", "aa"),
        ("bounty_board_signing_key", "bb"),
        ("BOUNTY_BOARD_RELEASE_TARGET", "old"),
    ]
    .map(|(key, value)| (OsString::from(key), OsString::from(value)));
    let env = child_env(vars, &[("BOUNTY_BOARD_RELEASE_TARGET", "windows-x86_64")]);
    let shown: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| (k.to_string_lossy().into(), v.to_string_lossy().into()))
        .collect();
    assert_eq!(
        shown,
        [
            ("PATH".into(), "C:/bin".into()),
            (
                "BOUNTY_BOARD_RELEASE_TARGET".into(),
                "windows-x86_64".into()
            )
        ]
    );
    // The steps of a real build get this process's environment, the same way.
    let checkout = Checkout::new();
    let programs = Programs::new();
    build(&build_of(&checkout, Mode::Full, &programs)).unwrap();
    for step in programs.steps() {
        assert!(step.env.iter().all(|(key, _)| {
            !KEY_ENVS
                .iter()
                .any(|name| key.to_string_lossy().eq_ignore_ascii_case(name))
        }));
    }
}

#[test]
fn unit_a_project_without_its_licence_file_stops_before_cargo_runs() {
    for (file, why) in [
        (
            "LICENSE",
            "LICENSE is missing: the bridge zip ships the licence beside the app",
        ),
        (
            "assets/icons/bounty-board.ico",
            "bounty-board.ico is missing: the installer shows the app's icon",
        ),
        (
            "installer/bounty-board.iss",
            "bounty-board.iss is missing: the installer is compiled from it",
        ),
    ] {
        let checkout = Checkout::new();
        fs::remove_file(checkout.layout.root.join(file)).unwrap();
        let programs = Programs::new();
        let error = build(&build_of(&checkout, Mode::Full, &programs)).unwrap_err();
        assert!(error.ends_with(why), "{error}");
        assert!(programs.steps().is_empty());
    }
}

#[test]
fn unit_the_zip_ships_the_licence_beside_the_app() {
    let checkout = Checkout::new();
    let programs = Programs::new();
    build(&build_of(&checkout, Mode::Full, &programs)).unwrap();
    let entries = zip_entries(&checkout.layout.dist.join(bridge_zip_name(version())));
    assert_eq!(
        entries[0],
        ("LICENSE".to_owned(), LICENCE.as_bytes().to_vec())
    );
}

#[test]
fn unit_a_folder_that_cant_be_written_is_a_failed_build() {
    let checkout = Checkout::new().with_programs();
    fs::write(&checkout.layout.dist, b"a file where the folder goes").unwrap();
    let programs = Programs::new();
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(error.contains("couldn't be made"), "{error}");
}

#[test]
fn unit_a_file_that_cant_be_copied_packed_or_replaced_is_a_failed_build() {
    let folder = tempfile::tempdir().unwrap();
    let gone = folder.path().join("gone.exe");
    let error =
        crate::package::build::pack(&folder.path().join("a.zip"), &[("x", &gone)]).unwrap_err();
    assert!(
        error.starts_with(&format!("{} couldn't be read", gone.display())),
        "{error}"
    );
    let nowhere = folder.path().join("no folder").join("a.zip");
    assert!(
        crate::package::build::pack(&nowhere, &[])
            .unwrap_err()
            .contains("couldn't be written")
    );
    // The portable's place is a folder: the copy fails.
    let checkout = Checkout::new().with_programs();
    fs::create_dir_all(
        checkout
            .layout
            .dist
            .join(asset_name(version(), TARGET))
            .join("in the way"),
    )
    .unwrap();
    let programs = Programs::new();
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(error.contains("couldn't be copied to"), "{error}");
    // The last setup's place is a folder: it can't be removed, so nothing is compiled.
    let checkout = Checkout::new().with_programs();
    fs::create_dir_all(
        checkout
            .layout
            .dist
            .join(installer_name(version(), TARGET))
            .join("in the way"),
    )
    .unwrap();
    let error = build(&build_of(&checkout, Mode::PackOnly, &programs)).unwrap_err();
    assert!(error.contains("couldn't be removed"), "{error}");
}
