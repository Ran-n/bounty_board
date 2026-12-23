/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.243275
+ Revised: 	2026/12/22 15:53:24.965685
*/

//! `HttpDownloader`: a release's checksum and signature first, then the build, streamed, checked against both
//! and kept as `bounty-board.exe`, in that order, with nothing partial left behind when any step fails (a cut
//! download, the app shutting down, a full disk) (`tests/adapters/test_update_download.py`, the transfer).

use super::{
    client, client_pausing,
    release_world::{B3, BUILD, SIG, World, checksum, nothing_but, program, signed},
};
use crate::files::HttpDownloader;
use bounty_board_core::{StopSignal, log_capture::logs_at};
use bounty_board_http::testing::{Reply, refused_url};
use bounty_board_update::{
    UpdateProblem,
    download::{CHUNK, PREFIX},
    names::EXECUTABLE,
    signature::test_keys,
    testing::{Files, release_with},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tracing::Level;

/// What a proven download leaves: the program, with its release's checksum line and signature beside it.
const KEPT: [&str; 3] = [
    EXECUTABLE,
    "bounty-board.exe.b3",
    "bounty-board.exe.minisig",
];

#[test]
fn test_the_happy_path_unpacks_the_app_and_deletes_the_zip() {
    let world = World::new();
    world.serve(&program());
    let kept = world.fetch().unwrap();
    assert_eq!(kept, world.target().join(EXECUTABLE));
    assert_eq!(fs::read(&kept).unwrap(), program());
    assert!(nothing_but(&world.target(), &KEPT));
}

#[test]
fn test_progress_is_reported_from_nothing_to_the_whole_size() {
    let world = World::new();
    let mut content = b"MZ".to_vec();
    content.extend((0..256_000_u32).map(|i| (i % 256) as u8));
    world.serve(&content);
    let mut seen = Vec::new();
    let total = content.len() as u64;
    world
        .fetch_watching(
            &world.release(),
            &mut |done, all| seen.push((done, all)),
            &StopSignal::new(),
        )
        .unwrap();
    assert_eq!(seen[0], (0, Some(total)));
    assert_eq!(*seen.last().unwrap(), (total, Some(total)));
    assert!(seen.windows(2).all(|pair| pair[0].0 <= pair[1].0));
}

#[test]
fn test_without_a_length_progress_has_no_total() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    world.serve_files(
        &b3,
        &signed(&b3, &content),
        Reply::ok(content.clone()).chunked(),
    );
    let mut seen = Vec::new();
    world
        .fetch_watching(
            &world.release(),
            &mut |done, all| seen.push((done, all)),
            &StopSignal::new(),
        )
        .unwrap();
    assert!(seen.iter().all(|(_, total)| total.is_none()));
    assert_eq!(seen.last().unwrap().0, content.len() as u64);
}

#[test]
fn regression_only_the_identity_encoding_in_those_letters_gives_a_total() {
    // Python compared the header with `!= "identity"`: `IDENTITY` is not taken for no compression.
    for (encoding, total) in [("identity", true), ("IDENTITY", false), ("gzip-ish", false)] {
        let world = World::new();
        let content = program();
        let b3 = checksum(&content);
        let build = Reply::ok(&content).header("content-encoding", encoding);
        world.serve_files(&b3, &signed(&b3, &content), build);
        let mut seen = Vec::new();
        world
            .fetch_watching(
                &world.release(),
                &mut |done, all| seen.push((done, all)),
                &StopSignal::new(),
            )
            .unwrap();
        let expected = total.then_some(content.len() as u64);
        assert!(
            seen.iter().all(|(_, all)| *all == expected),
            "{encoding}: {seen:?}"
        );
    }
}

#[test]
fn test_a_download_cut_short_is_refused() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    let cut = Reply::ok(&content).declaring(content.len() + 10);
    world.serve_files(&b3, &signed(&b3, &content), cut);
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable, "{error}");
    assert!(nothing_but(&world.target(), &[]));
}

#[test]
fn test_stopping_mid_download_leaves_no_partial_file() {
    let world = World::new();
    let mut content = b"MZ".to_vec();
    content.resize(CHUNK * 4, b'x');
    world.serve(&content);
    let stop = StopSignal::new();
    let stopping = stop.clone();
    let mut progress = move |done: u64, _total: Option<u64>| {
        if done >= CHUNK as u64 {
            stopping.set();
        }
    };
    let error = world
        .fetch_watching(&world.release(), &mut progress, &stop)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Cancelled, "{error}");
    assert!(nothing_but(&world.target(), &[]));
}

#[test]
fn test_a_missing_file_is_unreachable() {
    for missing in [B3, BUILD] {
        let world = World::new();
        world.serve(&program());
        world.server.route(missing, vec![Reply::status(404)]);
        let error = world.fetch().unwrap_err();
        assert_eq!(
            error.problem,
            UpdateProblem::Unreachable,
            "{missing}: {error}"
        );
        assert!(error.detail.contains("HTTP 404"), "{missing}: {error}");
    }
}

#[test]
fn test_being_offline_is_unreachable() {
    let world = World::new();
    let mut release = world.release();
    release.checksum_url = Some(refused_url(B3));
    let error = world.fetch_release(&release).unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable, "{error}");
}

#[test]
fn test_a_503_on_the_zip_is_tried_again() {
    let (client, pauses) = client_pausing();
    let world = World::with(HttpDownloader::new(client, vec![test_keys().1]));
    let content = program();
    let b3 = checksum(&content);
    world.serve_files(&b3, &signed(&b3, &content), Reply::status(503));
    world
        .server
        .route(BUILD, vec![Reply::status(503), Reply::ok(&content)]);
    assert!(world.fetch().unwrap().is_file());
    assert_eq!(pauses.lock().unwrap().len(), 1);
}

#[test]
fn test_githubs_redirect_to_its_file_host_is_followed() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    let server = &world.server;
    server.route(B3, vec![Reply::redirect(&server.url("/objects/b3"))]);
    server.route("/objects/b3", vec![Reply::ok(&b3)]);
    server.route(SIG, vec![Reply::redirect(&server.url("/objects/sig"))]);
    server.route("/objects/sig", vec![Reply::ok(signed(&b3, &content))]);
    server.route(BUILD, vec![Reply::redirect(&server.url("/objects/build"))]);
    server.route("/objects/build", vec![Reply::ok(&content)]);
    assert_eq!(world.fetch().unwrap().file_name().unwrap(), EXECUTABLE);
}

#[test]
fn test_a_folder_left_from_an_earlier_try_is_replaced() {
    let world = World::new();
    fs::create_dir_all(world.target()).unwrap();
    fs::write(world.target().join(EXECUTABLE), b"MZ an older try").unwrap();
    fs::write(world.target().join(format!("{PREFIX}killed")), b"MZ half").unwrap();
    world.serve(&program());
    let kept = world.fetch().unwrap();
    assert_eq!(fs::read(kept).unwrap(), program());
    assert!(nothing_but(&world.target(), &KEPT));
}

/// Denies this user the right to create files in `folder` until dropped.
#[cfg(windows)]
struct Unwritable(PathBuf);

#[cfg(windows)]
impl Unwritable {
    fn deny(folder: &Path) -> Self {
        fs::create_dir_all(folder).unwrap();
        icacls(folder, &["/deny", &format!("{}:(W)", user())]);
        Self(folder.to_path_buf())
    }
}

#[cfg(windows)]
impl Drop for Unwritable {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", &user()]);
    }
}

#[cfg(windows)]
fn user() -> String {
    std::env::var("USERNAME").unwrap()
}

#[cfg(windows)]
fn icacls(folder: &Path, arguments: &[&str]) {
    let status = std::process::Command::new("icacls")
        .arg(folder)
        .args(arguments)
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "icacls {arguments:?}");
}

#[cfg(windows)]
#[test]
fn test_a_disk_that_refuses_the_write_is_a_disk_problem() {
    let world = World::new();
    let _denied = Unwritable::deny(&world.target());
    world.serve(&program());
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk, "{error}");
}

#[test]
fn test_a_folder_windows_wont_create_is_a_disk_problem() {
    let world = World::new();
    fs::create_dir_all(world.target().parent().unwrap().parent().unwrap()).unwrap();
    fs::write(
        world.target().parent().unwrap(),
        b"a file where the folder goes",
    )
    .unwrap();
    world.serve(&program());
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Disk, "{error}");
}

#[test]
fn test_a_release_without_its_files_is_refused_at_once() {
    let world = World::new();
    assert!(
        world
            .fetch_release(&release_with("0.17.0", Files::None))
            .is_err()
    );
    assert!(!world.target().exists());
}

/// `content` as gzip writes it, in stored (uncompressed) deflate blocks: a valid gzip stream every reader takes.
fn gzip(content: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let mut blocks = content.chunks(0xffff).peekable();
    while let Some(block) = blocks.next() {
        out.push(u8::from(blocks.peek().is_none()));
        let length = block.len() as u16;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&(!length).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&crc32(content).to_le_bytes());
    out.extend_from_slice(&(content.len() as u32).to_le_bytes());
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[test]
fn test_a_compressed_answer_has_no_total_to_hold_it_to() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    let compressed = Reply::ok(gzip(&content)).header("content-encoding", "gzip");
    world.serve_files(&b3, &signed(&b3, &content), compressed);
    let mut totals = Vec::new();
    let kept = world
        .fetch_watching(
            &world.release(),
            &mut |_, total| totals.push(total),
            &StopSignal::new(),
        )
        .unwrap();
    assert!(totals.iter().all(Option::is_none), "{totals:?}");
    assert_eq!(fs::read(kept).unwrap(), content);
}

/// Opens `path` so that nobody may delete it while the handle lives.
#[cfg(windows)]
fn held(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

#[cfg(windows)]
#[test]
fn test_a_leftover_that_wont_delete_is_logged_not_raised() {
    let world = World::new();
    fs::create_dir_all(world.target()).unwrap();
    let (first, second) = (
        world.target().join(format!("{PREFIX}a")),
        world.target().join(format!("{PREFIX}b")),
    );
    fs::write(&first, b"x").unwrap();
    fs::write(&second, b"x").unwrap();
    let _handles = (held(&first), held(&second));
    world.serve(&program());
    let (kept, logs) = logs_at(Level::WARN, || world.fetch());
    assert!(kept.unwrap().is_file());
    assert_eq!(logs.matches("could not delete").count(), 2, "{logs}");
}

#[test]
fn test_removing_a_folder_that_isnt_there_is_quiet() {
    let world = World::new();
    world.serve(&program());
    let (kept, logs) = logs_at(Level::WARN, || world.fetch());
    assert!(kept.unwrap().is_file());
    assert_eq!(logs, "");
}

#[test]
fn test_a_download_bigger_than_any_release_is_stopped_and_removed() {
    let limit = CHUNK as u64 * 2;
    let mut content = b"MZ".to_vec();
    content.resize(CHUNK * 4, 7);
    for build in [Reply::ok(&content), Reply::ok(content.clone()).chunked()] {
        let downloader = HttpDownloader::new(client(), vec![test_keys().1])
            .with_limits(limit, Duration::from_secs(60));
        let world = World::with(downloader);
        let b3 = checksum(&content);
        world.serve_files(&b3, &signed(&b3, &content), build);
        let mut seen = Vec::new();
        let error = world
            .fetch_watching(
                &world.release(),
                &mut |done, _| seen.push(done),
                &StopSignal::new(),
            )
            .unwrap_err();
        assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
        assert!(nothing_but(&world.target(), &[]));
        assert!(
            seen.iter().all(|done| *done <= limit),
            "nothing past the limit was written: {seen:?}"
        );
    }
}

#[test]
fn test_a_download_that_takes_too_long_is_given_up() {
    let downloader =
        HttpDownloader::new(client(), vec![test_keys().1]).with_limits(u64::MAX, Duration::ZERO);
    let world = World::with(downloader);
    world.serve(&program());
    let (error, logs) = logs_at(Level::WARN, || world.fetch().unwrap_err());
    assert_eq!(error.problem, UpdateProblem::Unreachable, "{error}");
    assert!(logs.contains("took longer than 0 minutes"), "{logs}");
    assert!(nothing_but(&world.target(), &[]));
}

#[test]
fn test_an_encoding_the_client_does_not_undo_has_no_total_and_is_no_program() {
    let world = World::new();
    let content = program();
    let b3 = checksum(&content);
    let encoded = Reply::ok(b"\x0b\x02\x80not a program").header("content-encoding", "br");
    world.serve_files(&b3, &signed(&b3, &content), encoded);
    let mut totals = Vec::new();
    let error = world
        .fetch_watching(
            &world.release(),
            &mut |_, total| totals.push(total),
            &StopSignal::new(),
        )
        .unwrap_err();
    assert!(totals.iter().all(Option::is_none), "{totals:?}");
    assert_eq!(error.problem, UpdateProblem::Damaged, "{error}");
}

#[test]
fn unit_a_checksum_cut_short_is_refused_before_the_build() {
    let world = World::new();
    world.serve(&program());
    let cut = Reply::ok(b"ab").declaring(200);
    world.server.route(B3, vec![cut]);
    let error = world.fetch().unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable, "{error}");
    assert!(!world.build_asked());
}
