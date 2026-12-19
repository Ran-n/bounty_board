/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:55.298032
+ Revised: 	2026/12/16 00:14:08.767772
*/

//! The files a signing writes beside an asset, all or nothing, and reading them back.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// A file placed beside the asset, and what it replaced, if anything.
pub(crate) struct Placed {
    pub(crate) path: PathBuf,
    pub(crate) before: Option<Vec<u8>>,
}

/// Writes each `(name, text)` beside `asset`, all or nothing: every file is first written to a temporary file in
/// the same folder, and only then renamed into place. A rename that fails takes back the ones already placed and
/// puts back what they replaced. The paths come back only once all are placed.
pub fn write_all_beside(
    asset: &Path,
    files: Vec<(String, String)>,
) -> Result<Vec<PathBuf>, String> {
    let staged = files
        .into_iter()
        .map(|(name, text)| stage(asset, &name, &text))
        .collect::<Result<Vec<_>, _>>()?;
    // What each replaces, read before any is placed: one that can't be read couldn't be put back.
    let kept = staged
        .iter()
        .map(|(_, path)| replaced(path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut placed: Vec<Placed> = Vec::new();
    for ((temporary, path), before) in staged.into_iter().zip(kept) {
        if let Err(error) = temporary.persist(&path) {
            return Err(undo(&placed, &path, &error.error));
        }
        placed.push(Placed { path, before });
    }
    Ok(placed.into_iter().map(|file| file.path).collect())
}

/// What `path` holds now, to put back if signing fails: none when there is no such file.
fn replaced(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!(
            "{} couldn't be read to keep it if signing fails: {error}; nothing was signed",
            path.display()
        )),
    }
}

/// `text` written to a new temporary file beside `asset`, and the path it is to be renamed to.
fn stage(asset: &Path, name: &str, text: &str) -> Result<(NamedTempFile, PathBuf), String> {
    let path = asset.with_file_name(name);
    let folder = asset.parent().unwrap_or(Path::new("."));
    let unwritten =
        |error: std::io::Error| format!("{} couldn't be written: {error}", path.display());
    let mut temporary = NamedTempFile::new_in(folder).map_err(unwritten)?;
    temporary
        .write_all(text.as_bytes())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(unwritten)?;
    Ok((temporary, path))
}

/// The message for a file that couldn't be placed, after taking back the ones that were, each to what it
/// replaced; a file that couldn't be taken back is named too, since it is then left.
pub(crate) fn undo(placed: &[Placed], failed: &Path, error: &std::io::Error) -> String {
    let mut message = format!("{} couldn't be written: {error}", failed.display());
    for Placed { path, before } in placed {
        let taken_back = match before {
            Some(bytes) => fs::write(path, bytes),
            None => fs::remove_file(path),
        };
        if let Err(error) = taken_back {
            message.push_str(&format!(
                "; {} couldn't be taken back: {error}",
                path.display()
            ));
        }
    }
    message
}

/// The file `name` beside `asset`, as bytes.
pub fn read_beside(asset: &Path, name: &str) -> Result<Vec<u8>, String> {
    let path = asset.with_file_name(name);
    fs::read(&path).map_err(|error| format!("{} couldn't be read: {error}", path.display()))
}
