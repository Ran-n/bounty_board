/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:54.885460
+ Revised: 	2026/12/15 20:49:54.885460
*/

//! `bounty-board-asset-name`: a release file's name, so the release workflow never spells out the naming rule.
//!
//! `bounty-board-asset-name <target>` prints this version's portable executable for `<target>`; with no target, the
//! one of the target this binary was built for (`BOUNTY_BOARD_RELEASE_TARGET`). `--setup` prints the installer's
//! name, `--bridge` the zip 0.x copies download, and `--published` every file a release must carry, one per line
//! (each asset with its `.b3` and signature), which the release workflow checks before publishing.

use bounty_board_update::names::{
    TARGETS, asset_name, bridge_zip_name, current_version, installer_name, published_files,
};

/// Which of a release's names to print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameForm {
    /// The portable executable this version's updater downloads.
    Portable,
    /// The installer.
    Setup,
    /// The zip 0.x copies download (it has no target).
    Bridge,
    /// Every file a release carries.
    Published,
}

impl NameForm {
    /// The form `argument` asks for, if it is one.
    pub fn asked_for(argument: &str) -> Option<Self> {
        match argument {
            "--setup" => Some(Self::Setup),
            "--bridge" => Some(Self::Bridge),
            "--published" => Some(Self::Published),
            _ => None,
        }
    }
}

/// The text `arguments` ask for: at most one form, then at most one target. Anything more is refused, because
/// leaving it out would print a name nobody asked for.
pub fn asked_name(arguments: &[&str], built_for: Option<&str>) -> Result<String, String> {
    let (form, rest) = match arguments {
        [first, rest @ ..] => match NameForm::asked_for(first) {
            Some(form) => (form, rest),
            None => (NameForm::Portable, arguments),
        },
        [] => (NameForm::Portable, arguments),
    };
    let given = match rest {
        [] => None,
        [target] => Some(*target),
        _ => return Err(usage()),
    };
    match form {
        NameForm::Bridge | NameForm::Published if given.is_some() => Err(usage()),
        NameForm::Bridge => Ok(bridge_zip_name(current_version())),
        NameForm::Published => Ok(published_files(current_version()).join("\n")),
        NameForm::Portable | NameForm::Setup => {
            chosen_target(given, built_for).map(|target| printed_name(form, target))
        }
    }
}

pub fn usage() -> String {
    format!(
        "Usage: bounty-board-asset-name [--setup] <target>   (one of {})\n       bounty-board-asset-name --bridge | --published",
        TARGETS.join(", ")
    )
}

/// This version's name for `target`, in the form asked for.
fn printed_name(form: NameForm, target: &str) -> String {
    let version = current_version();
    match form {
        NameForm::Setup => installer_name(version, target),
        _ => asset_name(version, target),
    }
}

/// The target named on the command line, or the one this binary was built for; an error message when there is
/// neither or the name isn't a supported target.
pub fn chosen_target<'a>(
    given: Option<&'a str>,
    built_for: Option<&'a str>,
) -> Result<&'a str, String> {
    let Some(target) = given.or(built_for) else {
        return Err(usage());
    };
    if !TARGETS.contains(&target) {
        return Err(format!(
            "Unknown target {target}; expected one of {}",
            TARGETS.join(", ")
        ));
    }
    Ok(target)
}
