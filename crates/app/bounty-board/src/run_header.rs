/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.489399
+ Revised: 	2026/12/22 19:51:44.181648
*/

//! The block each run's log starts with, as the Python app writes it (`bootstrap/run_header.py`): which build
//! wrote it, where its data lives, at what level, and its process. The data folder is written from `~` when it
//! is under the user's home, whose name is the Windows user name.

use crate::logging::Asked;
use std::path::{Path, PathBuf};

/// `path` with the user's home folder written as `~`.
pub fn shown_path(path: &Path, home: Option<&Path>) -> PathBuf {
    home.and_then(|home| path.strip_prefix(home).ok())
        .map_or_else(|| path.to_owned(), |rest| Path::new("~").join(rest))
}

/// Python's name for the level tracing calls `level`.
fn python_level(level: &str) -> String {
    match level {
        "warn" => "WARNING".to_owned(),
        "trace" => "NOTSET".to_owned(),
        other => other.to_uppercase(),
    }
}

/// The level line: the level `LOG_LEVEL` set, marked so, or the one the app's own targets log at now (`level`, as
/// tracing calls it: DEBUG while the Detailed log switch is on), as Python's effective level of `bounty_board`.
fn level_line(asked: &Asked, level: &str) -> String {
    match asked {
        Asked::Level { python, .. } => format!("log level {python} (from LOG_LEVEL)"),
        Asked::Nothing | Asked::Unknown(_) => format!("log level {}", python_level(level)),
    }
}

/// The header, one line each; `level` is what tracing calls the level the app's own targets log at now
/// ([`crate::logging::level`]), read when the header is written, as Python reads its logger's effective level.
pub fn header_lines(data_dir: &Path, asked: &Asked, level: &str) -> Vec<String> {
    let home = std::env::home_dir();
    let build = if cfg!(debug_assertions) {
        "a development build"
    } else {
        "a release build"
    };
    vec![
        format!(
            "==== Bounty Board {} started ====",
            env!("CARGO_PKG_VERSION")
        ),
        format!(
            "rust rewrite, {build}, {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        // Python's `windows {platform.version()}`
        format!(
            "windows {}",
            bounty_board_windows::windows_version().unwrap_or_else(|| "unknown".to_owned())
        ),
        format!(
            "data folder {}",
            shown_path(data_dir, home.as_deref()).display()
        ),
        level_line(asked, level),
        format!("pid {}", std::process::id()),
    ]
}

/// Write the header to the log, one line each.
pub fn log_run_header(data_dir: &Path, asked: &Asked) {
    for line in header_lines(data_dir, asked, crate::logging::level()) {
        tracing::info!(target: "bounty_board::startup", "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::{header_lines, log_run_header, shown_path};
    use crate::logging::Asked;
    use bounty_board_core::log_capture::logs_at;
    use std::path::Path;

    /// The workspace's version, as its manifest says it.
    fn workspace_version() -> String {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.toml");
        let text = std::fs::read_to_string(manifest).expect("the workspace's manifest");
        let package = text
            .split("[workspace.package]")
            .nth(1)
            .expect("its package table");
        let line = package
            .lines()
            .find(|line| line.trim_start().starts_with("version"))
            .expect("a version");
        line.split('"').nth(1).expect("a quoted version").to_owned()
    }

    #[test]
    fn test_log_run_header_writes_one_line_each() {
        let data = Path::new(r"D:\data");
        let ((), log) = logs_at(tracing::Level::INFO, || {
            log_run_header(data, &Asked::Nothing)
        });
        let lines: Vec<&str> = log.lines().collect();
        let expected = header_lines(data, &Asked::Nothing, crate::logging::level());
        assert_eq!(lines.len(), expected.len(), "{log}");
        for (logged, line) in lines.iter().zip(&expected) {
            assert!(logged.ends_with(line.as_str()), "{logged} is not {line}");
        }
    }

    /// The header (and every service's user agent) read the compiled-in version, which the workspace's manifest sets.
    #[test]
    fn test_the_version_the_app_reports_is_pyprojects() {
        let version = workspace_version();
        assert_eq!(bounty_board_windows::app_version(), version);
        let header = header_lines(Path::new(r"D:\data"), &Asked::Nothing, "info");
        assert_eq!(
            header[0],
            format!("==== Bounty Board {version} started ====")
        );
    }

    /// The README's version badge is written by hand: a release that misses it shows an old version on the forges.
    /// From 1.0 on it is the workspace version; a prerelease still shows the Python app's, `pyproject.toml`'s.
    #[test]
    fn test_the_readme_version_badge_is_the_released_apps() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let readme = std::fs::read_to_string(root.join("README.md")).expect("the README");
        let version = workspace_version();
        let shown = if version.contains('-') {
            let pyproject =
                std::fs::read_to_string(root.join("pyproject.toml")).expect("pyproject.toml");
            pyproject
                .lines()
                .find_map(|line| line.strip_prefix("version = "))
                .expect("the Python app's version")
                .trim_matches('"')
                .to_owned()
        } else {
            version
        };
        let badge = format!("![Version {shown}](https://img.shields.io/badge/version-{shown}-");
        assert!(readme.contains(&badge), "no {badge} in the README");
    }

    #[test]
    fn test_a_data_folder_under_home_is_written_from_tilde() {
        let home = Path::new(r"C:\Users\Somebody");
        let shown = shown_path(&home.join(r"AppData\Local\bounty_board"), Some(home));
        assert_eq!(shown, Path::new(r"~\AppData\Local\bounty_board"));
    }

    #[test]
    fn test_a_data_folder_elsewhere_is_written_in_full() {
        let shown = shown_path(Path::new(r"D:\data"), Some(Path::new(r"C:\Users\Somebody")));
        assert_eq!(shown, Path::new(r"D:\data"));
    }

    #[test]
    fn test_header_names_version_build_and_data_folder() {
        let lines = header_lines(Path::new(r"D:\data"), &Asked::Nothing, "info");
        assert_eq!(
            lines[0],
            format!(
                "==== Bounty Board {} started ====",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert!(lines.iter().any(|line| line == r"data folder D:\data"));
        assert!(lines.iter().any(|line| line == "log level INFO"));
    }

    /// Python's header names the Windows it ran on (`windows 10.0.19045`), and so do the diagnostics, which copy it.
    #[test]
    fn regression_the_header_names_the_windows_version() {
        let lines = header_lines(Path::new(r"D:\data"), &Asked::Nothing, "info");
        let version = bounty_board_windows::windows_version().expect("a version");
        assert!(lines.contains(&format!("windows {version}")), "{lines:?}");
        assert!(version.split('.').count() == 3, "{version}");
    }

    #[test]
    fn test_env_level_is_marked_from_log_level() {
        let lines = header_lines(
            Path::new(r"D:\data"),
            &Asked::Level {
                python: "DEBUG".into(),
                tracing: "debug",
            },
            "debug",
        );
        assert!(
            lines
                .iter()
                .any(|line| line == "log level DEBUG (from LOG_LEVEL)")
        );
    }
}
