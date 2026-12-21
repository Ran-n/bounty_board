/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 11:16:25.509971
+ Revised: 	2026/12/21 11:22:10.292924
*/

//! An input language switched on for one `desktop_real` test, and switched back after it. The input language is the
//! user's: with Windows' default of one input method for every app, the switch shows in every window, and a layout
//! loaded for the test would stay in the language bar until sign-out. So nothing is loaded unless the user already has
//! the input method, the language they had comes back when the test ends (passed or failed), and a layout the test
//! had to load is unloaded again.

use super::App;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, LPARAM},
    System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY, RegGetValueW},
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyboardLayout, GetKeyboardLayoutList, HKL, KLF_SUBSTITUTE_OK, LoadKeyboardLayoutW,
            UnloadKeyboardLayout,
        },
        WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST},
    },
};

/// How long the window's thread may take to take an input language.
const SWITCH_WAIT: Duration = Duration::from_secs(5);
/// How often the window's input language is looked at while waiting.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// An input method as Windows keeps it: its language and the text service that composes for it.
pub struct InputMethod {
    /// What the input method is, for the messages.
    pub name: &'static str,
    /// The language's keyboard layout, as Windows names it (such as `00000411`).
    pub layout: &'static str,
    /// The language's tag under the user's `Control Panel\International\User Profile`.
    pub tag: &'static str,
    /// The text service's profile, as the user's language list names it: `<language>:{<service>}{<profile>}`.
    pub profile: &'static str,
}

/// The Microsoft IME for Japanese.
pub const JAPANESE_IME: InputMethod = InputMethod {
    name: "the Microsoft IME for Japanese",
    layout: "00000411",
    tag: "ja",
    profile: "0411:{03B5835F-F03C-411B-9CE2-AA23E1171E36}{A76C93D9-5523-4E90-AAFA-4DB112F9AC76}",
};

impl InputMethod {
    /// The text service's profile, where Windows registers it for every user.
    fn service_key(&self) -> String {
        let (language, ids) = self.profile.split_once(':').unwrap_or(("", self.profile));
        let (service, profile) = ids.split_at(ids.find("}{").map_or(0, |end| end + 1));
        let language = u16::from_str_radix(language, 16).unwrap_or_default();
        format!(r"SOFTWARE\Microsoft\CTF\TIP\{service}\LanguageProfile\0x{language:08x}\{profile}")
    }

    /// Fails, before anything is loaded, unless Windows has the text service and the user has it among their input
    /// languages: a bare keyboard layout would type plain letters, and the test would fail for the wrong reason.
    fn check_installed(&self) {
        let service = self.service_key();
        assert!(
            registry_has(HKEY_LOCAL_MACHINE, &service, "Description"),
            "{} is not installed on this PC (no HKLM\\{service}): add the language in Settings, Time & Language, \
             Language, with its input method, then run this test again",
            self.name
        );
        let languages = format!(r"Control Panel\International\User Profile\{}", self.tag);
        assert!(
            registry_has(HKEY_CURRENT_USER, &languages, self.profile),
            "{} is not among this user's input languages (no {} in HKCU\\{languages}): add it in Settings, Time & \
             Language, Language, then run this test again",
            self.name,
            self.profile
        );
    }
}

/// The input language a window took for a test; dropping it gives the window back the one it had and unloads a
/// layout the test loaded.
pub struct InputLanguage<'a> {
    app: &'a App,
    before: HKL,
    loaded: Option<HKL>,
}

impl App {
    /// Have this window's keyboard take `method`'s input language, as the language bar does, and wait until it has.
    /// Fails with what to install when the user doesn't have the input method. For `desktop_real` tests only.
    pub fn input_language(&self, method: &InputMethod) -> InputLanguage<'_> {
        method.check_installed();
        let language = u16::from_str_radix(method.layout, 16).unwrap_or_default();
        let before = layout_of(self);
        let (wanted, loaded) = match installed_layouts()
            .into_iter()
            .find(|&hkl| language_of(hkl) == language)
        {
            Some(hkl) => (hkl, None),
            None => {
                let hkl = load(method.layout);
                (hkl, Some(hkl))
            }
        };
        let taken = InputLanguage {
            app: self,
            before,
            loaded,
        };
        switch_to(self, wanted);
        taken
    }
}

impl InputLanguage<'_> {
    /// Give the window back its input language now, failing when it can't (a drop only reports that).
    pub fn restore(mut self) {
        let failure = self.give_back();
        std::mem::forget(self);
        if let Err(failure) = failure {
            panic!("{failure}");
        }
    }

    fn give_back(&mut self) -> Result<(), String> {
        let switched = try_switch_to(self.app, self.before);
        let unloaded = match self.loaded.take() {
            // SAFETY: a layout this test loaded, no longer the window's.
            Some(hkl) if unsafe { UnloadKeyboardLayout(hkl) } == 0 => Err(format!(
                "the input language the test loaded would not unload: {}",
                std::io::Error::last_os_error()
            )),
            _ => Ok(()),
        };
        switched.and(unloaded)
    }
}

impl Drop for InputLanguage<'_> {
    fn drop(&mut self) {
        if let Err(failure) = self.give_back() {
            // A drop during a failed test must not panic again: the failure is told on stderr, as tests tell theirs.
            eprintln!("{failure}");
        }
    }
}

/// The input language of the thread that runs `app`'s window.
fn layout_of(app: &App) -> HKL {
    // SAFETY: a window of the process this test started; its process ID isn't asked for.
    let thread = unsafe { GetWindowThreadProcessId(app.window(), std::ptr::null_mut()) };
    // SAFETY: a plain question about a live thread.
    unsafe { GetKeyboardLayout(thread) }
}

/// The input languages loaded in this session.
fn installed_layouts() -> Vec<HKL> {
    // SAFETY: a null list asks only for the count.
    let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
    let mut layouts = vec![std::ptr::null_mut(); usize::try_from(count).unwrap_or_default()];
    // SAFETY: `layouts` holds `count` handles.
    let filled = unsafe { GetKeyboardLayoutList(count, layouts.as_mut_ptr()) };
    layouts.truncate(usize::try_from(filled).unwrap_or_default());
    layouts
}

/// The language an input language's handle is for: its low word.
fn language_of(hkl: HKL) -> u16 {
    (hkl as usize & 0xffff) as u16
}

fn load(layout: &str) -> HKL {
    let name: Vec<u16> = layout.encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a live, NUL-ended string.
    let hkl = unsafe { LoadKeyboardLayoutW(name.as_ptr(), KLF_SUBSTITUTE_OK) };
    assert!(
        !hkl.is_null(),
        "the input language {layout} would not load: {}",
        std::io::Error::last_os_error()
    );
    hkl
}

fn switch_to(app: &App, hkl: HKL) {
    if let Err(failure) = try_switch_to(app, hkl) {
        panic!("{failure}");
    }
}

/// Ask the window to take the input language `hkl` and wait until its thread has it.
fn try_switch_to(app: &App, hkl: HKL) -> Result<(), String> {
    // SAFETY: a window of the process this test started; the handle is the system's.
    let asked = unsafe { PostMessageW(app.window(), WM_INPUTLANGCHANGEREQUEST, 0, hkl as LPARAM) };
    if asked == 0 {
        return Err(format!(
            "the input language could not be asked for: {}",
            std::io::Error::last_os_error()
        ));
    }
    let deadline = Instant::now() + SWITCH_WAIT;
    while layout_of(app) != hkl {
        if Instant::now() >= deadline {
            return Err(format!(
                "the window did not take the input language {hkl:?}: it has {:?}",
                layout_of(app)
            ));
        }
        std::thread::sleep(LOOK_EVERY);
    }
    Ok(())
}

/// Whether the registry key `key` under `root` has the value `value`; a failure other than its absence fails.
fn registry_has(root: HKEY, key: &str, value: &str) -> bool {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key_name, value_name) = (wide(key), wide(value));
    // SAFETY: live NUL-ended strings; no data is asked for, only whether the value is there.
    let found = unsafe {
        RegGetValueW(
            root,
            key_name.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_ANY,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    match found {
        0 => true,
        ERROR_FILE_NOT_FOUND => false,
        error => panic!(
            "the registry value {value} of {key} could not be read: {}",
            std::io::Error::from_raw_os_error(error as i32)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{HKEY_LOCAL_MACHINE, HKL, JAPANESE_IME, language_of, registry_has};

    #[test]
    fn test_the_japanese_ime_is_looked_for_where_windows_registers_it() {
        assert_eq!(
            JAPANESE_IME.service_key(),
            r"SOFTWARE\Microsoft\CTF\TIP\{03B5835F-F03C-411B-9CE2-AA23E1171E36}\LanguageProfile\0x00000411\{A76C93D9-5523-4E90-AAFA-4DB112F9AC76}"
        );
    }

    #[test]
    fn test_an_input_language_is_for_the_language_of_its_low_word() {
        assert_eq!(language_of(0x0411_0411_usize as HKL), 0x0411);
        assert_eq!(language_of(0xf002_0409_usize as HKL), 0x0409);
    }

    #[test]
    fn test_the_registry_tells_a_value_that_is_there_from_one_that_is_not() {
        let windows = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(registry_has(HKEY_LOCAL_MACHINE, windows, "ProductName"));
        assert!(!registry_has(HKEY_LOCAL_MACHINE, windows, "no such value"));
        assert!(!registry_has(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\no such key",
            "ProductName"
        ));
    }
}
