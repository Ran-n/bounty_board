/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.711848
+ Revised: 	2026/12/15 20:49:52.711848
*/

//! The system's display language, as a locale tag (`es_ES`) (`adapters/system_locale.py`).
//!
//! On Windows the user's UI language (what Windows itself is shown in), which can differ from the regional format
//! settings; then the process locale (Python's `locale.getlocale()`); then the usual environment variables.

const TARGET: &str = "bounty_board::system_locale";
const ENV_NAMES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// Where the language is looked up, behind a trait for the tests.
pub trait LocaleSource {
    /// Windows' UI language id, or `None` off Windows.
    fn ui_language(&self) -> Option<u16>;
    /// The locale name of a language id (`es-ES`), or `None` when Windows doesn't know it.
    fn locale_name(&self, lcid: u16) -> Option<String>;
    /// The locale the process runs in (`it_IT`, `es-ES`), or `None` when it has none but `C`.
    fn process_locale(&self) -> Option<String>;
    /// An environment variable.
    fn env(&self, name: &str) -> Option<String>;
}

/// The tag of the system's language, or `""` (logged) when it can't be told.
pub fn system_locale_tag(source: &dyn LocaleSource) -> String {
    if let Some(lcid) = source.ui_language() {
        if let Some(name) = source.locale_name(lcid) {
            return name.replace('-', "_");
        }
        tracing::warn!(target: TARGET, "unknown Windows display language id {lcid:#06x}");
    }
    if let Some(name) = source.process_locale().filter(|name| !name.is_empty()) {
        return name.replace('-', "_");
    }
    let found = ENV_NAMES
        .iter()
        .find_map(|name| source.env(name).filter(|value| !value.is_empty()));
    found.unwrap_or_else(|| {
        tracing::warn!(target: TARGET, "system language unknown; using the default");
        String::new()
    })
}

/// The system itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct System;

impl LocaleSource for System {
    #[cfg(windows)]
    fn ui_language(&self) -> Option<u16> {
        // SAFETY: no arguments; it only reads the user's setting.
        Some(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() })
    }

    #[cfg(not(windows))]
    fn ui_language(&self) -> Option<u16> {
        None
    }

    #[cfg(windows)]
    fn locale_name(&self, lcid: u16) -> Option<String> {
        let mut buffer = [0_u16; 85];
        // SAFETY: the buffer holds LOCALE_NAME_MAX_LENGTH (85) characters, as given.
        let length = unsafe {
            windows_sys::Win32::Globalization::LCIDToLocaleName(
                u32::from(lcid),
                buffer.as_mut_ptr(),
                85,
                0,
            )
        };
        let length = usize::try_from(length).ok().filter(|length| *length > 1)?;
        Some(String::from_utf16_lossy(&buffer[..length - 1]))
    }

    #[cfg(not(windows))]
    fn locale_name(&self, _lcid: u16) -> Option<String> {
        None
    }

    /// The user's locale (the regional format), which is what a C program gets from `setlocale(LC_ALL, "")`.
    #[cfg(windows)]
    fn process_locale(&self) -> Option<String> {
        let mut buffer = [0_u16; 85];
        // SAFETY: the buffer holds LOCALE_NAME_MAX_LENGTH (85) characters, as given.
        let length = unsafe {
            windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buffer.as_mut_ptr(), 85)
        };
        let length = usize::try_from(length).ok().filter(|length| *length > 1)?;
        Some(String::from_utf16_lossy(&buffer[..length - 1]))
    }

    /// The `LC_CTYPE` locale the environment chooses, without its encoding (`it_IT.UTF-8` is `it_IT`).
    #[cfg(not(windows))]
    fn process_locale(&self) -> Option<String> {
        ctype_locale(|name| self.env(name))
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

/// The locale `LC_CTYPE` takes from the environment (`LC_ALL`, `LC_CTYPE`, then `LANG`), without its encoding or
/// modifier; `None` for `C` and `POSIX`, which name no language.
pub fn ctype_locale(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let value = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|name| env(name).filter(|value| !value.is_empty()))?;
    let name = value.split(['.', '@']).next().unwrap_or_default();
    (!name.is_empty() && name != "C" && name != "POSIX").then(|| name.to_owned())
}
