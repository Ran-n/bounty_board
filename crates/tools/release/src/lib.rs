/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.538705
+ Revised: 	2026/12/21 14:32:25.080829
*/

//! Release tools (from Orin's `tools/release`): `bounty-board-sign` (keygen, public, sign, sign-bridge, verify,
//! keys), `bounty-board-asset-name`, the 0.x bridge signature and `bounty-board-package`, the Windows release build. The binaries only run [`sign::run`] and
//! [`asset_name::asked_name`] and print what they answer.

pub mod asset_name;
pub mod assets;
pub mod bridge;
pub mod files;
pub mod keys;
pub mod package;
pub mod sign;

#[cfg(test)]
mod tests;

use bounty_board_update::signature::{SECRET_KEY, SignatureError};
use std::process::ExitCode;

/// Why a key or signature was refused, in the words of someone at a terminal.
pub fn reason(error: SignatureError) -> String {
    match error {
        SignatureError::Parse(SECRET_KEY) => "the secret key isn't 64 hex digits".to_owned(),
        other => other.to_string(),
    }
}

/// Prints `answer` (to standard output, or the reason to standard error) and gives the exit code.
pub fn finish(answer: Result<String, String>) -> ExitCode {
    match answer {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
