/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:23.103427
+ Revised: 	2026/12/15 18:57:23.070620
*/

//! `tests/adapters/test_picture_files.py`: `HttpPictureFiles` against a local stand-in and a temporary folder.

use super::server::{Answer, Server};
use crate::fetch::Limits;
use crate::files::{HttpPictureFiles, resolved_or_kept, without_verbatim};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::pictures::PictureFiles;
use bounty_board_http::{Request, USER_AGENT};
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;
use std::net::TcpListener;
use std::path::Path;
use tempfile::TempDir;

pub(super) const URL: &str = "http://img.test/prizes/Playmat.WEBP?v=2";
/// `URL` as log lines and errors show it: without its query.
const SHOWN: &str = "http://img.test/prizes/Playmat.WEBP?…";

/// A small red PNG.
pub(super) fn png() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let written = RgbImage::from_pixel(4, 3, Rgb([255, 0, 0])).write_to(&mut out, ImageFormat::Png);
    assert!(written.is_ok(), "{written:?}");
    out.into_inner()
}

pub(super) fn folder() -> TempDir {
    tempfile::tempdir().unwrap_or_else(|error| panic!("a temporary folder: {error}"))
}

/// The stand-in answering every picture with `answer`.
pub(super) fn host(answer: impl Fn() -> Answer + Send + Sync + 'static) -> Server {
    Server::start(move |_| answer())
}

pub(super) fn files(server: &Server, dir: &Path) -> HttpPictureFiles {
    HttpPictureFiles::new(dir.join("pictures"), server.proxied())
}

/// The names of the files in `dir` (none when it doesn't exist).
pub(super) fn listed(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The picture lines logged, from what `logs_at` captured.
fn picture_lines(logged: &str) -> Vec<&str> {
    logged
        .lines()
        .filter_map(|line| {
            line.split_once(" bounty_board::picture_files: ")
                .map(|(_, message)| message)
        })
        .collect()
}

#[test]
fn test_download_saves_under_the_urls_blake3_name() {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let files = files(&server, dir.path());
    assert!(!files.has(URL) && files.local_path(URL).is_none());
    assert!(files.download(URL).is_ok());
    let name = format!("{}.webp", blake3::hash(URL.as_bytes()).to_hex());
    let path = dir.path().join("pictures").join(name);
    assert_eq!(files.path_for(URL), path);
    assert_eq!(std::fs::read(&path).ok(), Some(png()));
    let resolved = std::fs::canonicalize(&path).map(without_verbatim).ok();
    assert!(files.has(URL) && files.local_path(URL) == resolved);
    assert!(resolved.is_some_and(|resolved| !resolved.to_string_lossy().starts_with(r"\\?\")));
    assert_eq!(
        server.seen()[0].header("user-agent").as_deref(),
        Some(USER_AGENT)
    );
    assert_eq!(server.seen()[0].target, "/prizes/Playmat.WEBP?v=2");
    assert!(
        !listed(&dir.path().join("pictures"))
            .iter()
            .any(|name| name.ends_with(".part"))
    );
}

#[test]
fn test_url_without_a_usable_extension_gets_a_generic_one() {
    let files = HttpPictureFiles::new("pictures", host(|| Answer::status(200)).client());
    for url in [
        "https://img.test/picture",
        "https://img.test/picture.toolongext",
    ] {
        assert_eq!(
            files.path_for(url).extension().and_then(|e| e.to_str()),
            Some("img")
        );
    }
}

#[test]
fn test_http_failure_raises_and_saves_nothing() {
    let (dir, server) = (folder(), host(|| Answer::status(404)));
    let files = files(&server, dir.path());
    assert!(files.download(URL).is_err());
    assert!(!files.has(URL));
}

#[test]
fn test_missing_picture_logs_one_line_with_the_status() {
    let (dir, server) = (folder(), host(|| Answer::status(404)));
    let (found, logged) = logs_at(tracing::Level::DEBUG, || {
        files(&server, dir.path()).download(URL)
    });
    let error = found
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains("HTTP 404 Not Found"), "{error}");
    assert_eq!(
        picture_lines(&logged),
        [format!(
            "prize picture {SHOWN} unavailable: HTTP 404 Not Found"
        )]
    );
    assert!(
        logged
            .lines()
            .any(|line| line.contains(" WARN ") && line.contains("picture_files"))
    );
}

#[test]
fn test_network_error_raises() {
    let dir = folder();
    let address = TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr());
    let url = format!(
        "http://{}/offline.png",
        address.unwrap_or_else(|error| panic!("{error}"))
    );
    let client = host(|| Answer::status(200)).client();
    // the transport's own reason, as the client gives it for this dead address ("offline" in Python's test)
    let reason = client
        .open(&Request::get(&url))
        .err()
        .map(|error| error.reason().to_string())
        .unwrap_or_else(|| panic!("{url} answered"));
    let files = HttpPictureFiles::new(dir.path(), client);
    let error = files
        .download(&url)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(!reason.is_empty());
    assert_eq!(error, format!("{url}: {reason}"));
}

#[test]
fn test_unwritable_folder_raises() {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let blocker = dir.path().join("pictures");
    assert!(std::fs::write(&blocker, "a file where the folder should be").is_ok());
    let (found, logged) = logs_at(tracing::Level::ERROR, || {
        files(&server, dir.path()).download(URL)
    });
    assert!(found.is_err());
    assert!(picture_lines(&logged)[0].starts_with(&format!("saving prize picture {SHOWN} to ")));
}

#[test]
fn test_a_half_written_copy_is_not_a_saved_picture() {
    let dir = folder();
    let files = files(&host(|| Answer::status(200)), dir.path());
    let path = files.path_for(URL);
    let half = path.with_file_name(format!(
        "{}.part",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    assert!(std::fs::create_dir_all(dir.path().join("pictures")).is_ok());
    assert!(std::fs::write(half, b"im").is_ok());
    assert!(files.local_path(URL).is_none() && !files.has(URL));
}

#[test]
fn test_the_kind_of_picture_is_named_in_the_log() {
    let (dir, server) = (folder(), host(|| Answer::status(404)));
    let files = HttpPictureFiles::new(dir.path().join("products"), server.proxied())
        .with_kind("product picture");
    let (found, logged) = logs_at(tracing::Level::WARN, || files.download(URL));
    assert!(found.is_err());
    let expected = format!("product picture {SHOWN} unavailable: HTTP 404 Not Found");
    assert_eq!(
        picture_lines(&logged).last().copied(),
        Some(expected.as_str())
    );
}

/// An HTML challenge page or a cut-off body used to be saved as the picture and never fetched again.
#[test]
fn regression_a_2xx_answer_that_is_not_a_picture_is_refused_and_not_saved() {
    let bodies = [
        b"<html>Just a moment...</html>".to_vec(),
        png()[..20].to_vec(),
        Vec::new(),
    ];
    for body in bodies {
        let (dir, server) = (folder(), host(move || Answer::status(200).body(&body)));
        let files = files(&server, dir.path());
        let (found, logged) = logs_at(tracing::Level::WARN, || files.download(URL));
        let error = found
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(error.contains("not a readable picture"), "{error}");
        assert!(!files.has(URL) && listed(&dir.path().join("pictures")).is_empty());
        assert!(logged.contains("prize picture") && logged.contains("unavailable"));
    }
}

fn refused_with(limits: Limits) -> String {
    let (dir, server) = (folder(), host(|| Answer::status(200).body(&png())));
    let files = files(&server, dir.path()).with_limits(limits);
    let error = files
        .download(URL)
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(!files.has(URL));
    error
}

/// A download used to be held whole in memory and saved whatever its size.
#[test]
fn regression_a_picture_over_the_size_cap_is_refused_while_downloading() {
    let max_bytes = png().len() - 1;
    let error = refused_with(Limits {
        max_bytes,
        ..Limits::default()
    });
    assert!(error.contains("bigger than"), "{error}");
}

/// PIL's DecompressionBombError is not an OSError and used to escape.
#[test]
fn regression_a_decompression_bomb_is_a_picture_error() {
    let error = refused_with(Limits {
        max_pixels: 2,
        ..Limits::default()
    });
    assert!(error.contains("DecompressionBombError"), "{error}");
}

/// httpx raises InvalidURL, which isn't an HTTPError, for a scraped address with a control character: it escaped
/// the download as a raw error.
#[test]
fn regression_an_address_httpx_cannot_parse_is_a_picture_error() {
    let (dir, server) = (folder(), host(|| Answer::status(200)));
    let files = files(&server, dir.path());
    assert!(files.download("https://img.test/a\x00b.png").is_err());
    assert!(!files.has("https://img.test/a\x00b.png") && server.seen().is_empty());
}

/// Queries can carry tokens: log lines and errors show the address without one.
#[test]
fn test_a_failed_download_names_the_picture_without_its_query() {
    let (dir, server) = (folder(), host(|| Answer::status(404)));
    let (found, logged) = logs_at(tracing::Level::WARN, || {
        files(&server, dir.path()).download(URL)
    });
    let error = found
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(error.contains(SHOWN) && !error.contains("v=2"), "{error}");
    assert!(!logged.contains("v=2"));
}

#[test]
fn unit_a_path_that_cannot_be_made_absolute_is_kept_with_a_warning() {
    let failed = Err(std::io::ErrorKind::NotFound.into());
    let (kept, logged) = logs_at(tracing::Level::WARN, || {
        crate::files::absolute_or_kept(failed, "pictures/a.png".into())
    });
    assert_eq!(kept, Path::new("pictures/a.png"));
    assert!(logged.contains("pictures/a.png kept relative, the working folder is unknown"));
}

#[test]
fn unit_a_picture_cut_short_is_refused() {
    let (dir, server) = (
        folder(),
        host(|| Answer::status(200).body(&png()).cut_short()),
    );
    let error = files(&server, dir.path())
        .download(URL)
        .err()
        .map(|error| error.to_string());
    assert!(error.is_some_and(|error| error.starts_with(&format!("{SHOWN}: "))));
    // PIL's verdicts: the chunk after the header cut inside its name, the file can't be identified; the pixels'
    // chunk begun and cut short, an OSError
    for (cut, kind) in [(40, "UnidentifiedImageError"), (45, "OSError")] {
        let start = png()[..cut].to_vec();
        let (dir, server) = (folder(), host(move || Answer::status(200).body(&start)));
        let error = files(&server, dir.path())
            .download(URL)
            .err()
            .map(|error| error.to_string());
        let expected = format!("{SHOWN}: not a readable picture ({kind})");
        assert_eq!(error, Some(expected), "{cut}");
    }
}

/// A folder reached through `link`, which points at `real` (a junction on Windows, which needs no rights).
fn linked_folder(real: &Path, link: &Path) {
    std::fs::create_dir_all(real).unwrap_or_else(|error| panic!("{error}"));
    #[cfg(windows)]
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(real)
        .output()
        .map(|output| output.status.success());
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(real, link).map(|()| true);
    assert!(matches!(made, Ok(true)), "{made:?}");
}

/// Python's `local_path` is `path.resolve()`: a pictures folder reached through a link names the real one.
#[test]
fn regression_the_local_path_follows_links_as_python_resolves_it() {
    let dir = folder();
    let (real, link) = (dir.path().join("real"), dir.path().join("link"));
    linked_folder(&real, &link);
    let server = host(|| Answer::status(200).body(&png()));
    let files = HttpPictureFiles::new(link.join("pictures"), server.proxied());
    assert!(files.download(URL).is_ok());
    let name = files.path_for(URL).file_name().map(ToOwned::to_owned);
    let real_folder = std::fs::canonicalize(&real).map(without_verbatim);
    let expected = real_folder
        .ok()
        .zip(name)
        .map(|(at, name)| at.join("pictures").join(name));
    assert_eq!(files.local_path(URL), expected);
}

#[test]
fn unit_resolved_paths_are_written_as_python_writes_them() {
    let cases = [
        (r"\\?\C:\Users\a\p.png", r"C:\Users\a\p.png"),
        (r"\\?\UNC\host\share\p.png", r"\\host\share\p.png"),
        (r"\\?\Volume{1}\p.png", r"\\?\Volume{1}\p.png"),
        (r"C:\p.png", r"C:\p.png"),
        ("/srv/p.png", "/srv/p.png"),
    ];
    for (resolved, written) in cases {
        assert_eq!(
            without_verbatim(resolved.into()),
            Path::new(written),
            "{resolved}"
        );
    }
}

#[test]
fn unit_a_path_whose_links_cannot_be_followed_is_kept_absolute_with_a_warning() {
    let failed = Err(std::io::ErrorKind::PermissionDenied.into());
    let (kept, logged) = logs_at(tracing::Level::WARN, || {
        resolved_or_kept(failed, "pictures/a.png".into())
    });
    assert_eq!(std::path::absolute("pictures/a.png").ok(), Some(kept));
    assert!(
        logged.contains("pictures/a.png kept as it is, its links can't be followed"),
        "{logged}"
    );
}

/// A path Windows holds but that isn't Unicode (a lone surrogate) is kept as it is.
#[cfg(windows)]
#[test]
fn unit_a_resolved_path_that_is_not_unicode_is_kept() {
    use std::os::windows::ffi::OsStringExt;
    let mut wide: Vec<u16> = r"\\?\C:\a".encode_utf16().collect();
    wide.push(0xD800);
    let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&wide));
    assert_eq!(without_verbatim(path.clone()), path);
}
