/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.294813
+ Revised: 	2026/12/23 15:00:12.608387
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

    /// Write one whole line (with its line end), rotating first when it would reach the limit. A rotation that fails (a
    /// program holds an old file) costs no line: it goes to the file as it is, the failure is returned, and the next
    /// line tries the rotation again.
    pub fn write_line(&mut self, line: &[u8]) -> io::Result<()> {
        let size = u64::try_from(line.len()).unwrap_or(u64::MAX);
        let rotated = if self.length > 0 && self.length.saturating_add(size) >= self.limit {
            self.rotate()
        } else {
            Ok(())
        };
        let file = match self.file.as_mut() {
            Some(file) => file,
            None => self.file.insert(append(&self.path)?),
        };
        file.write_all(line)?;
        self.length = self.length.saturating_add(size);
        rotated
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Closed first: Windows won't rename a file that is open. The full log steps aside before the old ones move, so a
        // rotation that can't be done, tried again at every line, never pushes the old ones out.
        self.file = None;
        let mut aside = self.path.as_os_str().to_owned();
        aside.push(".rotating");
        let aside = PathBuf::from(aside);
        fs::rename(&self.path, &aside)?;
        if let Err(error) = self.shift(&aside) {
            fs::rename(&aside, &self.path)?;
            return Err(error);
        }
        self.length = 0;
        Ok(())
    }

    /// Moves each old log one place on, and the full one in `aside` to the first.
    fn shift(&self, aside: &Path) -> io::Result<()> {
        for index in (1..self.backups).rev() {
            let from = numbered(&self.path, index);
            if from.exists() {
                fs::rename(&from, numbered(&self.path, index + 1))?;
            }
        }
        fs::rename(aside, numbered(&self.path, 1))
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
