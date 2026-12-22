/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.706579
+ Revised: 	2026/12/22 02:54:12.419299
*/

//! What a start tells the PC and the person: the logon entry, the AppUserModelID, and the box of a failed start.

use crate::{
    composition::BuildError,
    failure::{ErrorBox, Failure, tests::Recorded},
    one_language::language_alone,
    options::Options,
    paths::DataFolder,
    start::{
        APP_ID_KEY, Handed, Real, World, carry_over_logon, real::build_failed, register_app_id,
        start_failed,
    },
};
use bounty_board_core::{APP_USER_MODEL_ID, log_capture::logs_at};
use bounty_board_database::OpenError;
use bounty_board_ui_workspace::Runner;
use bounty_board_windows::{RegKey, Registry, RegistryAutostart, registry::ScratchKey};
use std::{
    collections::HashMap,
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

/// A registry in memory, which may refuse everything.
#[derive(Default)]
struct Memory {
    values: Mutex<HashMap<(String, String), String>>,
    refused: bool,
}

impl Memory {
    fn refusal(&self) -> io::Result<()> {
        if self.refused {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Access is denied",
            ));
        }
        Ok(())
    }
    fn value(&self, key: &str, name: &str) -> Option<String> {
        let values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        values.get(&(key.to_owned(), name.to_owned())).cloned()
    }
}

impl Registry for Memory {
    fn read(&self, key: RegKey<'_>, name: &str) -> io::Result<String> {
        self.refusal()?;
        self.value(key.path, name)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn write(&self, key: RegKey<'_>, name: &str, value: &str) -> io::Result<()> {
        self.refusal()?;
        let mut values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        values.insert((key.path.to_owned(), name.to_owned()), value.to_owned());
        Ok(())
    }
    fn delete(&self, key: RegKey<'_>, name: &str) -> io::Result<()> {
        self.refusal()?;
        let mut values = self.values.lock().unwrap_or_else(PoisonError::into_inner);
        values.remove(&(key.path.to_owned(), name.to_owned()));
        Ok(())
    }
    fn subkeys(&self, _key: RegKey<'_>) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

/// The 0.x entry's carry-over, refused as the sync can be (`start::tests`'s
/// `regression_a_logon_entry_the_registry_refuses_is_logged_and_the_app_still_starts`): said in Python's words.
#[test]
fn entry_point_a_0x_logon_entry_the_registry_refuses_is_logged() {
    let refusing = Arc::new(Memory {
        refused: true,
        ..Memory::default()
    });
    let autostart =
        RegistryAutostart::new(refusing, r#""C:\apps\bb\bounty-board.exe" --minimized"#);
    let ((), log) = logs_at(tracing::Level::ERROR, || {
        carry_over_logon(&autostart, Path::new(r"C:\apps\bb"))
    });
    assert!(
        log.contains("the start-at-logon entry could not be brought in line with the setting")
            && log.contains("Access is denied"),
        "{log}"
    );
}

#[test]
fn entry_point_a_0x_logon_entry_is_carried_over_to_this_program() {
    let folder = Path::new(r"C:\apps\bb");
    let old = format!(
        r#""{}" -c "import os, subprocess; os.environ['BOUNTY_BOARD_MINIMIZED'] = '1'; subprocess.Popen([r'{}'])""#,
        folder.join("pythonw.exe").display(),
        folder.join("bounty-board.exe").display()
    );
    let registry = Arc::new(Memory::default());
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    registry
        .write(RegKey::user(run), "BountyBoard", &old)
        .expect("written");
    let command = r#""C:\apps\bb\bounty-board.exe" --minimized"#;
    carry_over_logon(&RegistryAutostart::new(registry.clone(), command), folder);
    assert_eq!(registry.value(run, "BountyBoard").as_deref(), Some(command));
}

#[test]
fn entry_point_the_apps_id_is_registered_for_its_notifications() {
    assert_eq!(APP_ID_KEY, r"Software\Classes\AppUserModelId");
    // On a scratch key of the user's, deleted after: the key under it doesn't exist yet, and is made.
    let scratch = ScratchKey::new("app-id");
    register_app_id(
        APP_USER_MODEL_ID,
        &format!(r"{}\HKCU\{APP_ID_KEY}", scratch.base),
    )
    .expect("registered");
    let registry = scratch.registry();
    let key = format!(r"{APP_ID_KEY}\{APP_USER_MODEL_ID}");
    assert_eq!(
        registry
            .read(RegKey::user(&key), "DisplayName")
            .expect("written"),
        "Bounty Board"
    );
    register_app_id(
        APP_USER_MODEL_ID,
        &format!(r"{}\HKCU\{APP_ID_KEY}", scratch.base),
    )
    .expect("and again at the next start");
}

#[test]
fn unit_the_uninstaller_deletes_the_apps_id() {
    // Each start writes the key; nothing took it away when the app was uninstalled.
    let script = include_str!("../../../../../../installer/bounty-board.iss");
    let id = bounty_board_core::APP_USER_MODEL_ID;
    assert!(script.contains(&format!("#define AppUserModelId \"{id}\"")));
    // The root is a define of its own, so the installer's tests can name a scratch PC's root instead.
    assert!(script.contains(&format!("#define AppUserModelIdRoot \"{APP_ID_KEY}\"")));
    assert!(
        script.contains("#define AppUserModelIdKey AppUserModelIdRoot + \"\\\" + AppUserModelId")
    );
    assert!(script.contains("RegDeleteKeyIncludingSubkeys(HKCU, '{#AppUserModelIdKey}')"));
    // The installer's tests name their own AppId and no AppUserModelId: their uninstall must not delete the real key.
    let guard = "#ifdef AppId\n  #ifndef AppUserModelId\n    #define AppUserModelId \"com.breren.BountyBoard.test\"";
    let script = script.replace("\r\n", "\n");
    let guarded = script.find(guard).expect("a test build's own id");
    let default = script.find("#ifndef AppId").expect("the real AppId");
    assert!(guarded < default, "decided before the real AppId is set");
    let uninstall = script
        .split("procedure CurUninstallStepChanged")
        .nth(1)
        .expect("an uninstall step");
    assert!(uninstall.contains("DeleteAppUserModelId;"), "{uninstall}");
}

/// The app's world on a scratch data folder, telling in a box it writes down.
fn telling(scratch: &Path, error_box: &Arc<Recorded>) -> Real {
    telling_as(Runner::TestDriver, scratch, error_box)
}

/// The same, for a run of `runner`.
pub(super) fn telling_as(runner: Runner, scratch: &Path, error_box: &Arc<Recorded>) -> Real {
    let data = DataFolder::at(scratch.to_owned()).expect("a data folder");
    unopened(runner, error_box).on(data)
}

/// A world of `runner` with no data folder or log yet, telling in `error_box`.
pub(super) fn unopened(runner: Runner, error_box: &Arc<Recorded>) -> Real {
    struct Shared(Arc<Recorded>);
    impl ErrorBox for Shared {
        fn show(&self, text: &str) -> Result<(), String> {
            ErrorBox::show(&*self.0, text)
        }
    }
    let options = Options {
        runner,
        ..Options::default()
    };
    let real = Real::new(options, &Handed::nothing(Instant::now()), Ok(()));
    real.telling(Box::new(Shared(error_box.clone())))
}

#[test]
fn regression_a_database_from_a_newer_version_is_said_in_a_box() {
    // Going back to an older version after a newer one upgraded the database ended the app without a word.
    let _alone = language_alone();
    let before = (
        bounty_board_i18n::system_language(),
        bounty_board_i18n::language(),
    );
    let failure = build_failed(
        &BuildError::Database(OpenError::TooNew { version: 9 }),
        "es_ES",
    );
    let language = bounty_board_i18n::language();
    let Some(told) = &failure.told else {
        panic!("{failure:?}")
    };
    assert_eq!(*told, bounty_board_i18n::t("startup.database_newer"));
    assert!(told.contains("Bounty Board"));
    assert_eq!(
        language, "es",
        "before the settings are read, the system's language is used"
    );
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let error_box = Arc::new(Recorded::default());
    telling(scratch.path(), &error_box).tell(&failure);
    assert_eq!(error_box.shown(), std::slice::from_ref(told));
    bounty_board_i18n::configure(Some(before.0));
    bounty_board_i18n::choose(before.1);
}

#[test]
fn test_any_other_start_up_failure_names_the_log_folder() {
    let _alone = language_alone();
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let error_box = Arc::new(Recorded::default());
    telling(scratch.path(), &error_box).tell(&Failure::start("database is locked"));
    let logs = scratch.path().join("logs");
    assert_eq!(error_box.shown(), [start_failed(&logs)]);
    assert!(start_failed(&logs).contains(&logs.display().to_string()));
}

/// The language a person's run speaks after telling `failure`, from `other`, a language that isn't the system's; and
/// what the box said.
pub(super) fn spoken_after(
    real: Real,
    failure: &Failure,
    other: &str,
    error_box: &Arc<Recorded>,
) -> (&'static str, Vec<String>) {
    bounty_board_i18n::choose(other);
    let mut real = real;
    real.tell(failure);
    (bounty_board_i18n::language(), error_box.shown())
}

#[test]
fn regression_a_window_that_cannot_open_is_told_in_the_language_the_settings_chose() {
    // The window failed to open once the use cases had taken the settings' language: the box switched to the
    // system's and said it in that one, and the app went on speaking it.
    let _alone = language_alone();
    let before = (
        bounty_board_i18n::system_language(),
        bounty_board_i18n::language(),
    );
    crate::start::real::pc::speak_the_systems(&crate::start::real::pc::system_tag());
    let system = bounty_board_i18n::language();
    let other = if system == "ja" { "es" } else { "ja" };
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let failure = Failure::start("Bounty Board couldn't open its window: no display");
    let error_box = Arc::new(Recorded::default());
    let built = telling_as(Runner::Person, scratch.path(), &error_box).configured();
    let (spoken, shown) = spoken_after(built, &failure, other, &error_box);
    let logs = scratch.path().join("logs");
    bounty_board_i18n::choose(other);
    assert_eq!((spoken, shown), (other, vec![start_failed(&logs)]));
    let error_box = Arc::new(Recorded::default());
    let unbuilt = telling_as(Runner::Person, scratch.path(), &error_box);
    let (spoken, _) = spoken_after(unbuilt, &failure, other, &error_box);
    assert_eq!(
        spoken, system,
        "before the settings are read, the system's language is used"
    );
    bounty_board_i18n::configure(Some(before.0));
    bounty_board_i18n::choose(before.1);
}
