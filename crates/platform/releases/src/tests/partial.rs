/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 00:05:37.945679
+ Revised: 	2026/12/16 00:05:37.945679
*/

//! A partial download that won't delete when the transfer fails: logged at the time, as Python's `_remove` logs
//! it, and left for the next try (`adapters/update_download.py`).

use super::release_world::{checksum, signed};
use bounty_board_core::{StopSignal, log_capture::logs_at};
use bounty_board_update::{
    Body, FetchError, ReleaseFiles, UpdateDownloader, UpdateProblem, VerifiedDownloader, Watch,
    download::PREFIX, signature::test_keys, testing::release,
};
use std::{
    fs, io,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tracing::Level;

/// Files whose build, once its transfer has begun, has its partial file held open (no delete shared) and then
/// breaks off.
struct HoldingFiles {
    build: Vec<u8>,
    folder: PathBuf,
    held: Arc<Mutex<Option<fs::File>>>,
}

/// The reader of the build: holds the partial file, then fails.
struct Holding {
    folder: PathBuf,
    held: Arc<Mutex<Option<fs::File>>>,
}

/// The one partial download in `folder`.
fn partial_in(folder: &Path) -> PathBuf {
    let [entry] = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(PREFIX)
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    entry
}

impl io::Read for Holding {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        /// Others may read and write it, never delete it.
        const SHARE_READ_WRITE: u32 = 1 | 2;
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_WRITE)
            .open(partial_in(&self.folder))?;
        *self.held.lock().unwrap() = Some(file);
        Err(io::Error::new(
            io::ErrorKind::ConnectionReset,
            "connection reset",
        ))
    }
}

impl ReleaseFiles for HoldingFiles {
    fn open(&self, url: &str) -> Result<Body, FetchError> {
        let b3 = checksum(&self.build);
        let reader: Box<dyn io::Read + Send> = match url {
            url if url.ends_with(".b3") => Box::new(io::Cursor::new(b3.into_bytes())),
            url if url.ends_with(".minisig") => {
                Box::new(io::Cursor::new(signed(&b3, &self.build).into_bytes()))
            }
            _ => Box::new(Holding {
                folder: self.folder.clone(),
                held: self.held.clone(),
            }),
        };
        Ok(Body {
            length: None,
            reader,
        })
    }

    fn shown(&self, url: &str) -> String {
        url.to_owned()
    }
}

#[test]
fn regression_a_partial_download_that_wont_delete_is_logged_when_the_transfer_fails() {
    let folder = tempfile::tempdir().unwrap();
    let held = Arc::new(Mutex::new(None));
    let downloader = VerifiedDownloader::new(
        HoldingFiles {
            build: b"MZ build".to_vec(),
            folder: folder.path().to_path_buf(),
            held: held.clone(),
        },
        vec![test_keys().1],
    );
    assert_eq!(downloader.files().shown("u"), "u");
    let stop = StopSignal::new();
    let watch = Watch {
        progress: &mut |_, _| {},
        stop: &stop,
    };
    let (result, logs) = logs_at(Level::WARN, || {
        downloader.download(&release("0.17.0"), folder.path(), watch)
    });
    let error = result.unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable);
    assert!(error.detail.contains("connection reset"), "{error}");
    let partial = partial_in(folder.path());
    assert!(
        logs.contains(&format!("could not delete {}", partial.display())),
        "{logs}"
    );
    drop(held.lock().unwrap().take());
    fs::remove_file(partial).unwrap();
}
