/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.307170
+ Revised: 	2026/12/23 00:03:29.398306
*/

//! `SavedPictures` (`application/saved_pictures.py`), which the Python suite tested through the prize and product
//! pictures: missing ones downloaded side by side, failures skipped, a bug raised again, the stop honoured, saved
//! copies shown.

use crate::log_capture::logs_at;
use crate::panics::panic_text;
use crate::pictures::{
    Clearing, ImageSource, PictureError, PictureFiles, Removed, SavedPictures, WantedPictures,
};
use crate::stop::StopSignal;
use crate::store::StoreError;
use crate::testing::FakePictureFiles;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::{path::PathBuf, sync::Arc, time::SystemTime};

struct Wanted(Result<Vec<String>, StoreError>);

impl WantedPictures for Wanted {
    fn wanted(&self) -> Result<Vec<String>, StoreError> {
        self.0.clone()
    }
}

fn urls(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("https://img.test/{name}"))
        .collect()
}

#[test]
fn unit_only_missing_pictures_are_downloaded_once_each_and_failures_are_skipped() {
    let files = Arc::new(FakePictureFiles::with_saved(&["https://img.test/a.webp"]));
    files.fail("https://img.test/c.webp");
    let pictures = SavedPictures::new(files.clone(), "prize");
    let (saved, logged) = logs_at(tracing::Level::INFO, || {
        pictures.save(urls(&["a.webp", "b.webp", "b.webp", "c.webp"]), None)
    });
    assert_eq!(saved, 1);
    let mut downloaded = files.downloaded(); // in the order the workers got to them, which varies
    downloaded.sort();
    assert_eq!(downloaded, urls(&["b.webp", "c.webp"]));
    assert!(logged.contains("saved 1 prize picture(s)"), "{logged}");
    assert!(pictures.has("https://img.test/b.webp") && !pictures.has("https://img.test/c.webp"));
}

#[test]
fn unit_a_stop_interrupts_the_downloads_and_says_so() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = SavedPictures::new(files.clone(), "product");
    let stop = StopSignal::new();
    stop.set();
    let wanted = Wanted(Ok(urls(&["a.webp", "b.webp"])));
    let (saved, logged) = logs_at(tracing::Level::INFO, || {
        pictures.fill_missing(&wanted, &stop)
    });
    assert_eq!(saved, Ok(0));
    assert!(files.downloaded().is_empty());
    assert!(
        logged.contains("product picture downloads interrupted after 0"),
        "{logged}"
    );
}

#[test]
fn unit_wanted_pictures_are_filled_and_a_store_failure_is_returned() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = SavedPictures::new(files, "prize");
    let stop = StopSignal::new();
    assert_eq!(
        pictures.fill_missing(&Wanted(Ok(urls(&["a.webp"]))), &stop),
        Ok(1)
    );
    let broken = Wanted(Err(StoreError::Failed("locked".into())));
    assert_eq!(
        pictures.fill_missing(&broken, &stop),
        Err(StoreError::Failed("locked".into()))
    );
}

#[test]
fn unit_the_window_shows_the_saved_copy_else_the_address() {
    let pictures = SavedPictures::new(
        Arc::new(FakePictureFiles::with_saved(&["https://img.test/a.webp"])),
        "prize",
    );
    assert_eq!(
        pictures.image("https://img.test/a.webp"),
        ImageSource::File(PathBuf::from("C:/pictures/a.webp"))
    );
    let remote = "https://img.test/b.webp";
    assert_eq!(pictures.image(remote), ImageSource::Url(remote.to_owned()));
}

/// Picture files whose download of `bug` panics (a bug, not a picture that failed), the others as the fake does.
struct BuggyFiles {
    files: FakePictureFiles,
    bug: String,
}

impl PictureFiles for BuggyFiles {
    fn has(&self, url: &str) -> bool {
        self.files.has(url)
    }

    fn download(&self, url: &str) -> Result<(), PictureError> {
        assert_ne!(url, self.bug, "a bug in the download");
        self.files.download(url)
    }

    fn local_path(&self, url: &str) -> Option<PathBuf> {
        self.files.local_path(url)
    }
}

/// Python skipped only `PictureError` and raised any other failure out of `save()` and `fill_missing()`.
#[test]
fn unit_a_bug_in_a_download_is_raised_again_and_a_failed_picture_still_skipped() {
    let files = Arc::new(BuggyFiles {
        files: FakePictureFiles::default(),
        bug: "https://img.test/bug.webp".to_owned(),
    });
    files.files.fail("https://img.test/gone.webp");
    let pictures = SavedPictures::new(files.clone(), "prize");
    let names = ["gone.webp", "bug.webp", "fine.webp"];
    let raised = catch_unwind(AssertUnwindSafe(|| pictures.save(urls(&names), None))).err();
    let text = raised.as_deref().map(panic_text);
    assert!(
        text.is_some_and(|text| text.contains("a bug in the download")),
        "{text:?}"
    );
    let mut downloaded = files.files.downloaded();
    downloaded.sort();
    assert_eq!(downloaded, urls(&["fine.webp", "gone.webp"]));
    let wanted = Wanted(Ok(urls(&["bug.webp"])));
    let stop = StopSignal::new();
    let raised = catch_unwind(AssertUnwindSafe(|| pictures.fill_missing(&wanted, &stop))).err();
    assert!(raised.is_some(), "fill_missing swallowed the bug");
}

fn clearing<'a>(kept: &'a [String], stop: &'a StopSignal) -> Clearing<'a> {
    Clearing {
        kept,
        since: SystemTime::now(),
        stop,
    }
}

#[test]
fn unit_a_clear_out_keeps_the_kept_and_with_nothing_kept_deletes_nothing() {
    let files = Arc::new(FakePictureFiles::with_saved(&[
        "https://img.test/a.webp",
        "https://img.test/b.webp",
    ]));
    let pictures = SavedPictures::new(files.clone(), "product");
    let stop = StopSignal::new();
    assert_eq!(pictures.clear_out(&clearing(&[], &stop)), 0);
    assert!(
        files.clearings.lock().unwrap().is_empty(),
        "an empty list deletes nothing"
    );
    let kept = urls(&["a.webp"]);
    let (removed, logged) = logs_at(tracing::Level::INFO, || {
        pictures.clear_out(&clearing(&kept, &stop))
    });
    assert_eq!(removed, 1);
    assert!(
        logged.contains("deleted 1 product picture(s) no longer shown"),
        "{logged}"
    );
    assert!(pictures.has("https://img.test/a.webp") && !pictures.has("https://img.test/b.webp"));
}

#[test]
fn unit_a_folder_of_no_files_of_its_own_deletes_nothing() {
    let files = BuggyFiles {
        files: FakePictureFiles::with_saved(&["https://img.test/a.webp"]),
        bug: String::new(),
    };
    let stop = StopSignal::new();
    let kept = urls(&["b.webp"]);
    assert_eq!(
        files.remove_others(&clearing(&kept, &stop)),
        Removed::default()
    );
}

#[test]
fn unit_the_fake_picture_reader_answers_only_what_it_holds_and_keeps_what_was_asked() {
    use crate::pictures::PictureReader;
    use crate::testing::FakePictureReader;
    let reader = FakePictureReader::with([("https://x.test/a.png".to_owned(), b"png".to_vec())]);
    assert_eq!(reader.read("https://x.test/a.png"), Ok(b"png".to_vec()));
    assert_eq!(
        reader.read("https://x.test/b.png"),
        Err(PictureError("https://x.test/b.png: HTTP 404".to_owned()))
    );
    assert_eq!(
        reader.asked(),
        ["https://x.test/a.png", "https://x.test/b.png"],
        "every read is kept, in order"
    );
}
