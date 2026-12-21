/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.474208
+ Revised: 	2026/12/21 14:48:05.837700
*/

//! The app's AppUserModelID (`com.breren.BountyBoard`), which its toasts are sent as. Windows drops, without a word,
//! the toasts of a desktop app whose id it doesn't know: the id is named for this process, and registered for the
//! user (`HKCU\Software\Classes\AppUserModelId\<id>`, the name the toasts show), as Microsoft documents for apps that
//! aren't packaged. The portable program has no Start menu shortcut to carry it, so each start of the app writes it.
//! The key is made when it is missing, which the registry port (`Registry`: values of keys that exist) doesn't do.

use bounty_board_core::APP_USER_MODEL_ID;
use std::io;

/// Where Windows looks the ids of the user's apps up, under `HKEY_CURRENT_USER`.
pub const APP_ID_KEY: &str = r"Software\Classes\AppUserModelId";
/// The name the toasts are shown under.
pub const DISPLAY_NAME: &str = "Bounty Board";

/// Name this process [`APP_USER_MODEL_ID`] and register it under the user's key `under` ([`APP_ID_KEY`], but in
/// tests); `Err` says what was refused.
pub fn register_app_id(under: &str) -> io::Result<()> {
    name_this_process()?;
    write_display_name(&format!(r"{under}\{APP_USER_MODEL_ID}"))
}

#[cfg(windows)]
fn name_this_process() -> io::Result<()> {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id = wide(APP_USER_MODEL_ID);
    // SAFETY: a NUL-terminated UTF-16 string that outlives the call.
    let answer = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    if answer < 0 {
        return Err(io::Error::other(format!(
            "Windows refused the id {APP_USER_MODEL_ID} (HRESULT {answer:#010x})"
        )));
    }
    Ok(())
}

/// Make the user's key `path` when it is missing, and set its `DisplayName`.
#[cfg(windows)]
fn write_display_name(path: &str) -> io::Result<()> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegSetValueExW,
    };
    let (path, name, value) = (wide(path), wide("DisplayName"), wide(DISPLAY_NAME));
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: the path is NUL-terminated and `key` is a valid place for the handle.
    let created = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &raw mut key,
            std::ptr::null_mut(),
        )
    };
    checked(created)?;
    let bytes = u32::try_from(value.len() * 2).map_err(io::Error::other)?;
    // SAFETY: the key is open for writing; the name and the data are NUL-terminated and `bytes` is the data's size.
    let set =
        unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, value.as_ptr().cast(), bytes) };
    // SAFETY: the handle RegCreateKeyExW gave, closed once.
    let closed = unsafe { RegCloseKey(key) };
    checked(set)?;
    checked(closed)
}

/// A registry call's answer as an error, when it is one.
#[cfg(windows)]
fn checked(status: u32) -> io::Result<()> {
    match i32::try_from(status) {
        Ok(0) => Ok(()),
        Ok(code) => Err(io::Error::from_raw_os_error(code)),
        Err(error) => Err(io::Error::other(error)),
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[cfg(not(windows))]
fn name_this_process() -> io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
fn write_display_name(_path: &str) -> io::Result<()> {
    Ok(())
}
