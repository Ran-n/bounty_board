/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:25.934460
+ Revised: 	2026/12/15 18:57:23.307778
*/

//! `tests/application/test_prize_pictures.py`, on the stores in memory: what Python's `seed` stored by running
//! a check (one tournament page with the fake site's prize pictures) is stored directly.

use super::barrier::Barrier;
use crate::prize_pictures::PrizePictures;
use crate::prizes::PrizePicture;
use crate::testing::{EventsState, FakeEventSource, MemoryUow, prize_pictures, store_site};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::panics::panic_text;
use bounty_board_core::pictures::{DOWNLOADS_AT_ONCE, ImageSource, PictureError, PictureFiles};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::testing::{FakePictureFiles, REG_URL, page, regional};
use jiff::Timestamp;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Download = Box<dyn Fn(&FakePictureFiles, &str) -> Result<(), PictureError> + Send + Sync>;

/// The fake picture files whose downloads go through `download` (Python's monkeypatched `download`), which is
/// given the fake to download with.
struct Hooked {
    files: Arc<FakePictureFiles>,
    download: Download,
}

impl PictureFiles for Hooked {
    fn has(&self, url: &str) -> bool {
        self.files.has(url)
    }

    fn download(&self, url: &str) -> Result<(), PictureError> {
        (self.download)(&self.files, url)
    }

    fn local_path(&self, url: &str) -> Option<PathBuf> {
        self.files.local_path(url)
    }
}

fn all_urls() -> Vec<String> {
    prize_pictures()
        .into_iter()
        .flat_map(|picture| picture.urls)
        .collect()
}

/// A world where a check of the fake site stored its one tournament page, which shows `gallery` (Python's
/// `seed`, which ran `wired.check.run()`).
fn seeded(gallery: Vec<PrizePicture>) -> MemoryUow<EventsState> {
    let (world, source) = (
        MemoryUow::new(EventsState::default()),
        FakeEventSource::default(),
    );
    source.set(|site| {
        site.pages = Some(Ok(vec![page(REG_URL)]));
        site.regionals
            .insert(REG_URL.to_owned(), Ok(vec![regional()]));
        site.pictures.insert(REG_URL.to_owned(), gallery);
    });
    let stored = store_site(&world, &source, Timestamp::UNIX_EPOCH);
    assert_eq!(stored, Ok(()));
    world
}

fn seed() -> MemoryUow<EventsState> {
    seeded(prize_pictures())
}

fn sorted(mut urls: Vec<String>) -> Vec<String> {
    urls.sort();
    urls
}

fn clear_failures(files: &FakePictureFiles) {
    files
        .failing
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

#[test]
fn test_fill_missing_saves_every_picture_once() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = PrizePictures::new(seed(), files.clone());
    assert_eq!(
        pictures.fill_missing(&StopSignal::new()),
        Ok(all_urls().len())
    );
    assert_eq!(pictures.fill_missing(&StopSignal::new()), Ok(0));
    // side by side: each once, in any order
    assert_eq!(sorted(files.downloaded()), sorted(all_urls()));
}

#[test]
fn test_failed_download_is_skipped_and_retried_next_time() {
    let files = Arc::new(FakePictureFiles::default());
    files.fail(&all_urls()[0]);
    let pictures = PrizePictures::new(seed(), files.clone());
    assert_eq!(
        pictures.fill_missing(&StopSignal::new()),
        Ok(all_urls().len() - 1)
    );
    clear_failures(&files);
    assert_eq!(pictures.fill_missing(&StopSignal::new()), Ok(1));
}

#[test]
fn test_fill_missing_honours_stop() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = PrizePictures::new(seed(), files.clone());
    let stop = StopSignal::new();
    stop.set();
    assert_eq!(pictures.fill_missing(&stop), Ok(0));
    assert!(files.downloaded().is_empty());
}

#[test]
fn test_image_is_the_saved_copy_else_the_url() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = PrizePictures::new(seed(), files.clone());
    let url = all_urls()[0].clone();
    assert_eq!(pictures.image(&url), ImageSource::Url(url.clone()));
    assert!(pictures.fill_missing(&StopSignal::new()).is_ok());
    let saved = files
        .local_path(&url)
        .unwrap_or_else(|| panic!("not saved"));
    assert_eq!(pictures.image(&url), ImageSource::File(saved));
    assert!(pictures.has(&url));
}

#[test]
fn test_nothing_to_save_without_prizes() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = PrizePictures::new(MemoryUow::new(EventsState::default()), files);
    assert_eq!(pictures.fill_missing(&StopSignal::new()), Ok(0));
}

/// `fill_missing` run on a thread of its own, as the scheduler's background lookups run it, saves every prize
/// picture within the 5 s Python's test waits for the thread. Python's `test_background_lookups_save_prize_pictures`
/// drives the scheduler itself; it is ported with the scheduler (C2's `model/check`), not here.
#[test]
fn unit_fill_missing_on_a_thread_of_its_own_saves_every_prize_picture() {
    let files = Arc::new(FakePictureFiles::default());
    let pictures = Arc::new(PrizePictures::new(seed(), files.clone()));
    let (done, finished) = std::sync::mpsc::channel();
    let lookups = std::thread::Builder::new()
        .name("bounty-board-lookup".to_owned())
        .spawn(move || done.send(pictures.fill_missing(&StopSignal::new())));
    let saved = finished.recv_timeout(Duration::from_secs(5));
    assert_eq!(saved, Ok(Ok(all_urls().len())));
    assert!(lookups.is_ok_and(|thread| thread.join().is_ok()));
    assert!(all_urls().iter().all(|url| files.has(url)));
}

#[test]
fn test_pictures_are_downloaded_side_by_side() {
    let barrier = Arc::new(Barrier::new(all_urls().len()));
    let waiting = Arc::clone(&barrier);
    let files = Arc::new(FakePictureFiles::default());
    let hooked = Hooked {
        files: files.clone(),
        // one download after the other would break the barrier
        download: Box::new(move |files, url| {
            waiting.wait();
            files.download(url)
        }),
    };
    assert!(all_urls().len() <= DOWNLOADS_AT_ONCE);
    let pictures = PrizePictures::new(seed(), Arc::new(hooked));
    assert_eq!(
        pictures.fill_missing(&StopSignal::new()),
        Ok(all_urls().len())
    );
}

#[test]
fn test_an_unexpected_download_failure_is_raised_after_the_others_are_saved() {
    let files = Arc::new(FakePictureFiles::default());
    let first = all_urls()[0].clone();
    let hooked = Hooked {
        files: files.clone(),
        download: Box::new(move |files, url| {
            assert_ne!(url, first, "bug");
            files.download(url)
        }),
    };
    let pictures = PrizePictures::new(seed(), Arc::new(hooked));
    let raised = catch_unwind(AssertUnwindSafe(|| {
        pictures.fill_missing(&StopSignal::new())
    }));
    let text = raised
        .err()
        .map(|panic| panic_text(panic.as_ref()).to_owned());
    assert!(
        text.is_some_and(|text| text.contains("bug")),
        "the bug was swallowed"
    );
    let saved = files
        .saved
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        saved.into_iter().collect::<Vec<_>>(),
        sorted(all_urls()[1..].to_vec())
    );
}

/// A stop set once every download had run (some failing) was logged as downloads interrupted.
#[test]
fn regression_failed_downloads_finished_before_a_stop_are_not_called_interrupted() {
    let files = Arc::new(FakePictureFiles::default());
    files.fail(&all_urls()[0]);
    let stop = StopSignal::new();
    let (setter, total) = (stop.clone(), all_urls().len());
    let hooked = Hooked {
        files: files.clone(),
        download: Box::new(move |files, url| {
            let outcome = files.download(url);
            if files.downloaded().len() == total {
                setter.set();
            }
            outcome
        }),
    };
    let pictures = PrizePictures::new(seed(), Arc::new(hooked));
    let (saved, logged) = logs_at(tracing::Level::INFO, || pictures.fill_missing(&stop));
    assert_eq!(saved, Ok(total - 1));
    assert!(!logged.contains("interrupted"), "{logged}");
}

/// Python ran one download at a time (`DOWNLOADS_AT_ONCE` set to 1), so the downloads after the first never
/// started. Core runs up to `DOWNLOADS_AT_ONCE` side by side, a number no test can change: the gallery is larger
/// than that, so those queued behind the first workers never start either, and the few that started beside the
/// first wait for the stop it sets and fail, unsaved (whatever order the threads run in).
#[test]
fn test_a_stop_mid_way_is_logged_as_interrupted() {
    let urls: Vec<String> = (0..=DOWNLOADS_AT_ONCE + 1)
        .map(|n| format!("https://img.test/{n}.webp"))
        .collect();
    let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
    let world = seeded(vec![PrizePicture::new("Many", &refs)]);
    let stop = StopSignal::new();
    let started = Arc::new(Mutex::new(Vec::new()));
    let (setter, first, seen) = (stop.clone(), urls[0].clone(), started.clone());
    let files = Arc::new(FakePictureFiles::default());
    let hooked = Hooked {
        files: files.clone(),
        download: Box::new(move |files, url| {
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(url.to_owned());
            if url != first {
                assert!(setter.wait(Duration::from_secs(5)), "the first never ran");
                return Err(PictureError("stopped".to_owned()));
            }
            let downloaded = files.download(url);
            setter.set();
            downloaded
        }),
    };
    let pictures = PrizePictures::new(world, Arc::new(hooked));
    let (saved, logged) = logs_at(tracing::Level::INFO, || pictures.fill_missing(&stop));
    assert_eq!(saved, Ok(1));
    assert!(
        logged.contains("prize picture downloads interrupted after 1"),
        "{logged}"
    );
    assert_eq!(files.downloaded().len(), 1);
    let started = started.lock().unwrap_or_else(PoisonError::into_inner).len();
    assert!(
        started <= DOWNLOADS_AT_ONCE && started < urls.len(),
        "{started} of {} downloads started",
        urls.len()
    );
}

#[test]
fn unit_a_store_that_fails_is_reported() {
    let world = seed();
    world.fail_with(Some(bounty_board_core::store::StoreError::Failed(
        "locked".to_owned(),
    )));
    let pictures = PrizePictures::new(world, Arc::new(FakePictureFiles::default()));
    assert!(pictures.fill_missing(&StopSignal::new()).is_err());
}
