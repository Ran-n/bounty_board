/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:00:43.451118
+ Revised: 	2026/12/22 02:00:43.451118
*/

//! The tests' hold on the language, which is the process's: every test that chooses it, compares with what it says,
//! or builds the app (whose use cases follow the settings' language, at once and on every save) holds it, so no
//! test's language changes under another's. Held again on the same thread, it is the same hold.

use std::{
    cell::Cell,
    ops::Deref,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// The one lock behind every [`LanguageHeld`].
static LANGUAGE: Mutex<()> = Mutex::new(());

thread_local! {
    /// This thread holds [`LANGUAGE`] already.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// The language is this test's until dropped.
pub struct LanguageHeld {
    guard: Option<MutexGuard<'static, ()>>,
}

impl Drop for LanguageHeld {
    fn drop(&mut self) {
        if self.guard.take().is_some() {
            HELD.set(false);
        }
    }
}

/// Hold the language: wait for any other test's hold to end; on a thread that holds it already, nothing more.
pub fn language_alone() -> LanguageHeld {
    if HELD.get() {
        return LanguageHeld { guard: None };
    }
    let guard = LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.set(true);
    LanguageHeld { guard: Some(guard) }
}

/// A scratch folder whose test holds the language (the app built on it follows its settings' language).
pub struct Scratch {
    folder: tempfile::TempDir,
    _language: LanguageHeld,
}

impl Scratch {
    pub fn make() -> Self {
        let language = language_alone();
        Self {
            folder: tempfile::tempdir().expect("a scratch folder"),
            _language: language,
        }
    }
}

impl Deref for Scratch {
    type Target = tempfile::TempDir;

    fn deref(&self) -> &tempfile::TempDir {
        &self.folder
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, LANGUAGE, Scratch, language_alone};
    use std::sync::{TryLockError, mpsc};

    fn locked_elsewhere() -> bool {
        let (said, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let locked = matches!(LANGUAGE.try_lock(), Err(TryLockError::WouldBlock));
            said.send(locked).expect("heard");
        });
        heard.recv().expect("said")
    }

    #[test]
    fn unit_a_second_hold_on_the_same_thread_is_the_same_hold() {
        let outer = language_alone();
        let inner = language_alone();
        drop(inner);
        assert!(HELD.get(), "the inner hold let nothing go");
        assert!(locked_elsewhere(), "another thread still waits");
        drop(outer);
        assert!(!HELD.get());
    }

    #[test]
    fn unit_a_scratch_folder_holds_the_language_until_dropped() {
        let scratch = Scratch::make();
        assert!(scratch.path().is_dir());
        assert!(locked_elsewhere());
        let folder = scratch.path().to_owned();
        drop(scratch);
        assert!(!folder.exists(), "the folder goes with it");
        assert!(!HELD.get());
    }
}
