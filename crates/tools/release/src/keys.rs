/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.376693
+ Revised: 	2026/12/16 00:48:14.032824
*/

//! The release keys: making one, showing its public half, and reading a secret one from a file, a hidden prompt
//! or a pipe. Signing with one is `assets`' work.

use crate::reason;
use bounty_board_core::text::strip;
use bounty_board_update::signature::{RELEASE_KEYS, generate, minisign, public_key};
use std::{
    fs,
    io::{IsTerminal, Read, Write},
    path::Path,
};

/// The `<secret-file>` that means the key is pasted or piped in instead of read from a file.
pub const NOT_A_FILE: &str = "-";

/// Writes a new secret key to `path`, never over an existing file (losing the key that signed the shipped
/// builds would leave them unable to update), and prints its public half.
pub fn keygen(path: &Path) -> Result<String, String> {
    let secret = generate().map_err(reason)?;
    write_new(path, |file| {
        writeln!(file, "{secret}")?;
        file.sync_all()
    })?;
    public(&secret)
}

/// Creates `path` and has `write` fill it. A file that couldn't be filled is removed: half a key is no key,
/// and it would refuse the next `keygen`.
pub(crate) fn write_new(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("{} couldn't be created: {error}", path.display()))?;
    write(&mut file).map_err(|error| {
        drop(file);
        let left = match fs::remove_file(path) {
            Ok(()) => String::new(),
            Err(error) => format!(", and the unfinished file couldn't be removed: {error}"),
        };
        format!("{} couldn't be written: {error}{left}", path.display())
    })
}

/// The public half of `secret`: the hex that goes in `RELEASE_KEYS`, then the same key as `minisign -P` takes it,
/// one per line.
pub fn public(secret: &str) -> Result<String, String> {
    let key = public_key(secret).map_err(reason)?;
    let minisign = minisign::public_key(&key).map_err(reason)?;
    Ok(format!("{key}\n{minisign}"))
}

/// The keys the app is built with in minisign's form, one per line: the signing key, then the backup.
pub fn keys() -> Result<String, String> {
    keys_in(RELEASE_KEYS)
}

pub(crate) fn keys_in(keys: &[&str]) -> Result<String, String> {
    if keys.is_empty() {
        return Err(
            "no release key is built in yet: make one with `bounty-board-sign keygen`".to_owned(),
        );
    }
    let shown = keys
        .iter()
        .map(|key| minisign::public_key(key).map_err(reason))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(shown.join("\n"))
}

/// The secret key in `path`, without the white space around it. When `path` is `-`: pasted at a prompt that
/// doesn't show it, or read from standard input when that isn't a terminal.
pub fn read_secret(path: &Path) -> Result<String, String> {
    let secret = if path == Path::new(NOT_A_FILE) {
        read_unseen()
    } else {
        fs::read_to_string(path)
            .map_err(|error| format!("{} couldn't be read: {error}", path.display()))
    }?;
    // Stripped as the Python build stripped its key (`str.strip`).
    Ok(strip(&secret).to_owned())
}

/// The key pasted at a prompt that doesn't show it, or piped in when standard input isn't a terminal.
fn read_unseen() -> Result<String, String> {
    if std::io::stdin().is_terminal() {
        prompt_hidden(|message| rpassword::prompt_password(message))
    } else {
        read_piped(std::io::stdin().lock())
    }
}

/// Asks for the key with `prompt`, which must not show what is typed.
pub(crate) fn prompt_hidden(
    prompt: impl FnOnce(&str) -> std::io::Result<String>,
) -> Result<String, String> {
    prompt("Paste the release key (it isn't shown), then press Enter: ")
        .map_err(|error| format!("the key couldn't be read from the terminal: {error}"))
}

/// The key read from `input` to its end.
pub(crate) fn read_piped(mut input: impl Read) -> Result<String, String> {
    let mut piped = String::new();
    input
        .read_to_string(&mut piped)
        .map(|_| piped)
        .map_err(|error| format!("the key couldn't be read from standard input: {error}"))
}
