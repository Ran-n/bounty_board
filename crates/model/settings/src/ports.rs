/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:03.901491
+ Revised: 	2026/12/23 21:55:14.317232
*/

//! Ports the settings need from the operating system: the credential store for secrets, the installed web
//! browsers, and start at logon. `platform/` implements them (`platform/vault`, `platform/windows`).

pub use bounty_board_core::failures::SecretVaultError;
use std::{
    fmt, io,
    path::{Path, PathBuf},
};

/// Secret name of the SMTP password.
pub const SMTP_PASSWORD: &str = "smtp_password";
/// Secret name of the Telegram bot token.
pub const TELEGRAM_TOKEN: &str = "telegram_token";

/// Secret name of one saved player's TCG+ session token.
pub fn tcg_plus_token(player_id: i64) -> String {
    format!("tcg_plus_token_{player_id}")
}

/// Secret name of the TCG+ account a saved player is signed in as (kept beside the token).
pub fn tcg_plus_account(player_id: i64) -> String {
    format!("tcg_plus_account_{player_id}")
}

/// Port: secrets that must not sit in plain files (the Windows Credential Manager).
pub trait SecretVault: Send + Sync {
    /// The secret, or `""` when none is stored.
    fn get(&self, name: &str) -> Result<String, SecretVaultError>;

    /// Stores the secret; an empty value clears it.
    fn set(&self, name: &str, value: &str) -> Result<(), SecretVaultError>;
}

/// Port: starting the app when the user signs in to Windows.
pub trait Autostart: Send + Sync {
    /// Whether the start-at-logon entry is there and starts this app as it is now.
    fn is_enabled(&self) -> io::Result<bool>;

    fn enable(&self) -> io::Result<()>;

    fn disable(&self) -> io::Result<()>;
}

/// A web browser installed on the PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledBrowser {
    /// The browser's registry key name (under StartMenuInternet): what the settings save.
    pub key: String,
    /// The name the browser gives itself, for the settings list.
    pub name: String,
    pub executable: PathBuf,
}

/// The browser could not be started; `browser` is its name, the reason is for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserLaunchError {
    pub browser: String,
    pub reason: String,
}

impl fmt::Display for BrowserLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.browser, self.reason)
    }
}

impl std::error::Error for BrowserLaunchError {}

/// Port: the web browsers installed on the PC, and opening a link in one of them.
pub trait BrowserCatalog: Send + Sync {
    fn installed(&self) -> Vec<InstalledBrowser>;

    /// Opens `url` in `browser`.
    fn launch(&self, browser: &InstalledBrowser, url: &str) -> Result<(), BrowserLaunchError>;
}

/// Port: the PC's file manager.
pub trait FolderOpener: Send + Sync {
    /// Shows what is in `folder` (one of the app's own: its data, its logs), or opens a text file the app wrote there;
    /// an error when Windows refuses, or when it isn't there.
    fn open(&self, folder: &Path) -> io::Result<()>;
}
