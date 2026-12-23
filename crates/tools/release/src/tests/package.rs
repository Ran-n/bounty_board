/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:32:23.292171
+ Revised: 	2026/12/21 14:32:23.292171
*/

//! `bounty-board-package` (`tests/test_build_windows.py`): a checkout in a scratch folder and programs that play
//! cargo, the release program and Inno Setup, each step recorded; signing with throwaway keys only.

mod build;
mod checks;
mod signing;
mod tools;

use crate::package::{
    build::{Build, Layout, Mode, Tools},
    system::{Ran, Run, Step},
};
use bounty_board_update::names::current_version;
use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
};

pub const LICENCE: &str = "licence text";

/// A checkout with the files a build reads, cargo's release folder and an empty `dist`.
pub struct Checkout {
    _folder: tempfile::TempDir,
    pub layout: Layout,
}

impl Checkout {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let root = folder.path().to_path_buf();
        for (path, text) in [
            ("LICENSE", LICENCE),
            ("assets/icons/bounty-board.ico", "\0\0\u{1}\0icon"),
            ("installer/bounty-board.iss", "; the script"),
        ] {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("a folder")).expect("its folder");
            fs::write(file, text).expect("a checkout file");
        }
        let layout = Layout {
            binaries: root.join("target").join("release"),
            dist: root.join("dist"),
            root,
        };
        Self {
            _folder: folder,
            layout,
        }
    }

    /// Cargo's release build, as if it had run.
    pub fn with_programs(self) -> Self {
        write_programs(&self.layout.binaries);
        self
    }
}

pub fn write_programs(binaries: &Path) {
    fs::create_dir_all(binaries).expect("the release folder");
    fs::write(binaries.join("bounty-board.exe"), b"MZ the app").expect("the app");
    fs::write(binaries.join("pythonw.exe"), b"MZ the helper").expect("the helper");
}

/// How a played program answers.
pub type Answer = Box<dyn Fn(&Step) -> io::Result<Ran>>;

/// Plays every program: cargo writes the programs, the program answers its version, ISCC writes the setup it is told
/// to. `answer` may replace any of them.
pub struct Programs {
    pub steps: RefCell<Vec<Step>>,
    pub answer: Option<Answer>,
}

impl Programs {
    pub fn new() -> Self {
        Self {
            steps: RefCell::new(Vec::new()),
            answer: None,
        }
    }

    pub fn answering(answer: impl Fn(&Step) -> io::Result<Ran> + 'static) -> Self {
        Self {
            steps: RefCell::new(Vec::new()),
            answer: Some(Box::new(answer)),
        }
    }

    pub fn steps(&self) -> Vec<Step> {
        self.steps.borrow().clone()
    }
}

pub fn ok() -> io::Result<Ran> {
    Ok(Ran {
        code: Some(0),
        stdout: String::new(),
    })
}

/// What the real program does with `step`.
pub fn as_built(step: &Step) -> io::Result<Ran> {
    let program = step
        .program
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    match program.as_str() {
        "cargo" => {
            write_programs(&step.cwd.join("target").join("release"));
            ok()
        }
        "bounty-board.exe" => Ok(Ran {
            code: Some(0),
            stdout: format!("Bounty Board {}\n", current_version()),
        }),
        "ISCC.exe" => {
            compile(step);
            ok()
        }
        other => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no {other} here"),
        )),
    }
}

/// What Inno Setup does with the command: the setup, named as told, in the `/O` folder.
pub fn compile(step: &Step) {
    let value = |prefix: &str| {
        step.args
            .iter()
            .find_map(|arg| arg.strip_prefix(prefix))
            .expect(prefix)
            .to_owned()
    };
    let out = PathBuf::from(value("/O"));
    let version = value("/DAppVersion=");
    fs::write(
        out.join(format!("{}.exe", value("/DOutputName="))),
        format!("setup {version}"),
    )
    .expect("the setup");
}

impl Run for Programs {
    fn run(&self, step: &Step) -> io::Result<Ran> {
        self.steps.borrow_mut().push(step.clone());
        match &self.answer {
            Some(answer) => answer(step),
            None => as_built(step),
        }
    }
}

pub const ISCC: &str = "C:/inno/ISCC.exe";
pub const FXC: &str = "C:/sdk/fxc.exe";

pub fn iscc() -> Result<PathBuf, String> {
    Ok(PathBuf::from(ISCC))
}

pub fn fxc() -> Result<PathBuf, String> {
    Ok(PathBuf::from(FXC))
}

/// A build of `checkout` with `programs`, the tools found.
pub fn build_of<'a>(checkout: &Checkout, mode: Mode, programs: &'a Programs) -> Build<'a> {
    Build {
        layout: checkout.layout.clone(),
        mode,
        run: programs,
        tools: Tools {
            iscc: &iscc,
            fxc: &fxc,
        },
    }
}

/// The file names of `paths`.
pub fn names(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}
