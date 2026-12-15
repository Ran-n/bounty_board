/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.294813
+ Revised: 	2026/12/15 10:34:28.483091
*/

//! A log file that rotates as Python's `RotatingFileHandler(maxBytes=5_000_000, backupCount=3)` does: before a
//! line that would take it to the limit, `.3` is dropped, `.2` becomes `.3`, `.1` becomes `.2`, and the file
//! becomes `.1`; the line starts a new file.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub struct RotatingFile {
    path: PathBuf,
    file: Option<File>,
    length: u64,
    limit: u64,
    backups: u32,
}

impl RotatingFile {
    pub fn open(path: PathBuf, limit: u64, backups: u32) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = append(&path)?;
        let length = file.metadata()?.len();
        Ok(Self {
            path,
            file: Some(file),
            length,
            limit,
            backups,
        })
    }

    /// Write one whole line (with its line end), rotating first when it would reach the limit.
    pub fn write_line(&mut self, line: &[u8]) -> io::Result<()> {
        let size = u64::try_from(line.len()).unwrap_or(u64::MAX);
        if self.length > 0 && self.length.saturating_add(size) >= self.limit {
            self.rotate()?;
        }
        let file = match self.file.as_mut() {
            Some(file) => file,
            None => self.file.insert(append(&self.path)?),
        };
        file.write_all(line)?;
        self.length = self.length.saturating_add(size);
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Closed first: Windows won't rename a file that is open.
        self.file = None;
        for index in (1..self.backups).rev() {
            let from = numbered(&self.path, index);
            if from.exists() {
                fs::rename(&from, numbered(&self.path, index + 1))?;
            }
        }
        let first = numbered(&self.path, 1);
        if first.exists() {
            fs::remove_file(&first)?;
        }
        fs::rename(&self.path, &first)?;
        self.length = 0;
        Ok(())
    }
}

fn numbered(path: &Path, index: u32) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

fn append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}
