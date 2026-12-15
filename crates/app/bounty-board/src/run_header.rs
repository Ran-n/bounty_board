/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.489399
+ Revised: 	2026/12/15 10:34:28.702091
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

/// The level line: the level `LOG_LEVEL` set, marked so, or INFO.
fn level_line(asked: &Asked) -> String {
    match asked {
        Asked::Level { python, .. } => format!("log level {python} (from LOG_LEVEL)"),
        Asked::Nothing | Asked::Unknown(_) => "log level INFO".to_owned(),
    }
}

/// The header, one line each.
pub fn header_lines(data_dir: &Path, asked: &Asked) -> Vec<String> {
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
        format!(
            "data folder {}",
            shown_path(data_dir, home.as_deref()).display()
        ),
        level_line(asked),
        format!("pid {}", std::process::id()),
    ]
}

#[cfg(test)]
mod tests {
    use super::{header_lines, shown_path};
    use crate::logging::Asked;
    use std::path::Path;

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
        let lines = header_lines(Path::new(r"D:\data"), &Asked::Nothing);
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

    #[test]
    fn test_env_level_is_marked_from_log_level() {
        let lines = header_lines(
            Path::new(r"D:\data"),
            &Asked::Level {
                python: "DEBUG".into(),
                tracing: "debug",
            },
        );
        assert!(
            lines
                .iter()
                .any(|line| line == "log level DEBUG (from LOG_LEVEL)")
        );
    }
}
