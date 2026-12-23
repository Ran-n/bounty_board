/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:53.606928
+ Revised: 	2026/12/16 00:48:14.220880
*/

//! The helper a 0.x copy starts, and its request read back (`tests/adapters/windows/test_update_install.py`, the
//! helper's start).

use super::fakes::{ENVIRONMENT, locked};
use crate::update::helper::PATH_SEPARATOR;
use crate::{
    packaged::UPDATED_ENV,
    process::Launch,
    update::{DETACHED, FINISH_FLAG, FinishArgs, helper_argv, helper_env, helper_launch},
};
use std::path::{Path, PathBuf};

/// The new version's unpacked folder and the app folder, as a 0.x copy names them.
fn folders(root: &Path) -> (PathBuf, PathBuf) {
    (
        root.join("updates").join("0.17.0").join("app"),
        root.join("apps").join("bb"),
    )
}

/// Sets the old copy's Python variables and an earlier update's flag while `run` runs.
fn with_old_environment<T>(run: impl FnOnce() -> T) -> T {
    let _one = locked(&ENVIRONMENT);
    let set = [
        ("PYTHONHOME", "C:/apps/old"),
        ("PYTHONINSPECT", "1"),
        (UPDATED_ENV, "0.15.0"),
    ];
    for (name, value) in set {
        // SAFETY: the tests that set these hold ENVIRONMENT, and take them out again below.
        unsafe { std::env::set_var(name, value) };
    }
    let result = run();
    for (name, _) in set {
        // SAFETY: as above.
        unsafe { std::env::remove_var(name) };
    }
    result
}

/// The helper's Python runs with the new version's home and code, and none of the old copy's variables.
fn assert_the_helpers_environment(start: &Launch, prepared: &Path) {
    let shown = |path: &Path| path.display().to_string();
    assert_eq!(
        start.env_value("PYTHONHOME"),
        Some(shown(prepared).as_str())
    );
    assert_eq!(
        (
            start.env_value("PYTHONINSPECT"),
            start.env_value(UPDATED_ENV)
        ),
        (None, None)
    );
    let paths: Vec<&str> = start
        .env_value("PYTHONPATH")
        .unwrap()
        .split(PATH_SEPARATOR)
        .collect();
    let code = ["data", "flutter_assets", "app", "app.zip"]
        .iter()
        .fold(prepared.to_path_buf(), |path, part| path.join(part));
    assert_eq!(
        paths,
        [shown(&code), shown(&prepared.join("site-packages"))]
    );
}

#[test]
fn test_the_helper_is_the_new_versions_python_running_from_its_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let (prepared, target) = folders(root.path());
    let start = with_old_environment(|| helper_launch(&prepared, &target, 4242, "0.16.1"));
    let shown = |path: &Path| path.display().to_string();
    let named = [
        shown(&prepared.join("pythonw.exe")),
        "-m".into(),
        "bounty_board".into(),
        FINISH_FLAG.into(),
    ];
    let source = [
        "--source".into(),
        shown(&prepared),
        "--target".into(),
        shown(&target),
    ];
    let rest = ["--wait-pid", "4242", "--from-version", "0.16.1"].map(String::from);
    let argv = start.argv();
    assert_eq!(argv, [named, source, rest].concat());
    assert_eq!(argv, helper_argv(&prepared, &target, 4242, "0.16.1"));
    assert_eq!(
        (start.cwd.as_deref(), start.flags),
        (Some(prepared.as_path()), DETACHED)
    );
    assert_the_helpers_environment(&start, &prepared);
    let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    let parsed = FinishArgs::parse(&args).unwrap();
    assert_eq!((&parsed.source, &parsed.target), (&prepared, &target));
    assert_eq!(
        (parsed.wait_pid, parsed.from_version.as_str()),
        (4242, "0.16.1")
    );
}

#[test]
fn unit_the_helpers_python_gets_its_own_home_and_none_of_the_old_ones() {
    let root = tempfile::tempdir().unwrap();
    let (prepared, _) = folders(root.path());
    let env = Launch {
        env: Some(with_old_environment(|| helper_env(&prepared))),
        ..Launch::new("x", Vec::<String>::new(), 0)
    };
    assert_the_helpers_environment(&env, &prepared);
    let paths: Vec<PathBuf> = std::env::split_paths(env.env_value("PYTHONPATH").unwrap()).collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
}

#[test]
fn regression_a_variable_named_as_an_added_one_once_upper_cased_is_replaced() {
    // Python's `os.environ` on Windows upper-cases names with `str.upper`: `ſ` (long s) becomes `S`, so this
    // variable is the helper's PYTHONNOUSERSITE and the helper's value replaces it.
    let name = "pythonnouser\u{17f}ite";
    let _one = locked(&ENVIRONMENT);
    // SAFETY: this test holds ENVIRONMENT, and takes the variable out again below.
    unsafe { std::env::set_var(name, "0") };
    let env = helper_env(Path::new(r"C:\new"));
    // SAFETY: as above.
    unsafe { std::env::remove_var(name) };
    let same: Vec<_> = env
        .iter()
        .filter(|(key, _)| key.to_uppercase() == "PYTHONNOUSERSITE")
        .collect();
    assert_eq!(
        same,
        [&("PYTHONNOUSERSITE".to_owned(), "1".to_owned())],
        "{env:?}"
    );
}

#[test]
fn unit_pythonpath_is_joined_as_text_even_around_a_separator_in_a_folder_name() {
    let root = tempfile::tempdir().unwrap();
    let prepared = root.path().join(format!("odd{PATH_SEPARATOR}name"));
    let env = Launch {
        env: Some(helper_env(&prepared)),
        ..Launch::new("x", Vec::<String>::new(), 0)
    };
    let path = env.env_value("PYTHONPATH").unwrap();
    assert!(
        path.ends_with(&format!("{}", prepared.join("site-packages").display())),
        "{path}"
    );
    assert!(path.starts_with(&prepared.display().to_string()), "{path}");
}

/// A whole request, without the pid and version.
const REQUEST: [&str; 7] = [
    "-m",
    "bounty_board",
    FINISH_FLAG,
    "--source",
    "a",
    "--target",
    "b",
];

#[test]
fn unit_what_isnt_a_helper_request_is_refused() {
    let refused: [Vec<&str>; 6] = [
        Vec::new(),
        REQUEST[..2].to_vec(),
        [&["-m", "other"][..], &REQUEST[2..]].concat(),
        REQUEST[..5].to_vec(),
        [&REQUEST[..], &["--wait-pid", "x"]].concat(),
        [&REQUEST[..], &["--odd"]].concat(),
    ];
    for args in refused {
        assert_eq!(FinishArgs::parse(&args), None, "{args:?}");
    }
}

#[test]
fn unit_a_helper_request_without_pid_or_version_gets_the_0x_defaults() {
    let bare = FinishArgs::parse(&REQUEST).unwrap();
    assert_eq!((bare.wait_pid, bare.from_version.as_str()), (0, "unknown"));
}
