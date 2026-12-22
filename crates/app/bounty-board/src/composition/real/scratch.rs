/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 02:44:34.410875
+ Revised: 	2026/12/22 02:54:12.322526
*/

//! The scratch PC: the switch that takes a person's run off the user's own registry, credential store and toast
//! identity. [`SCRATCH_PC_ENV`] names the run (`Launch::person` in the harness always sets it); when it is set, every place a
//! run reaches under the user's account is one of this run's own, the user's are never named. The switch only isolates:
//! it can narrow what a run reaches, never widen it, so honouring it in a release build is safe. Its value is
//! sanitised into a plain name, so it can't climb out of [`SCRATCH_REGISTRY_ROOT`] or name another service, and a set but
//! odd value still isolates (it is never read as "not set").

use super::Variables;
use crate::start::APP_ID_KEY;
use bounty_board_core::{
    APP_USER_MODEL_ID, SCRATCH_PC_ENV, SCRATCH_REGISTRY_ROOT, SCRATCH_SERVICE_PREFIX,
    TEST_APP_USER_MODEL_ID,
};
use bounty_board_vault::SERVICE;
/// The longest run name kept; longer names are cut, which keeps the registry and credential names short.
const MAX_RUN: usize = 64;
/// The run name of a switch set to nothing, or to nothing usable.
const UNNAMED: &str = "unnamed";

/// The places a run reaches under the user's account: the credential service, the AppUserModelID and the key it is
/// registered under (a full path under `HKEY_CURRENT_USER`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub service: String,
    pub app_id: String,
    pub app_id_root: String,
}

impl Names {
    /// The user's own places: the app's service, id and key.
    pub fn real() -> Self {
        Self {
            service: SERVICE.to_owned(),
            app_id: APP_USER_MODEL_ID.to_owned(),
            app_id_root: APP_ID_KEY.to_owned(),
        }
    }

    /// The places of the scratch PC `run`; its registry is [`registry_base`] under `HKEY_CURRENT_USER`, and the
    /// app id is registered under the `HKCU` part of that base, where a `WinRegistry::scratch` finds it.
    pub fn scratch(run: &str) -> Self {
        Self {
            service: format!("{SCRATCH_SERVICE_PREFIX}{run}"),
            app_id: TEST_APP_USER_MODEL_ID.to_owned(),
            app_id_root: format!(r"{}\HKCU\{APP_ID_KEY}", registry_base(run)),
        }
    }
}

/// The scratch PC `run`'s registry base under `HKEY_CURRENT_USER`: `Software\BountyBoardTests\<run>`.
pub fn registry_base(run: &str) -> String {
    format!(r"{SCRATCH_REGISTRY_ROOT}\{run}")
}

/// The run the switch names, sanitised; `None` when the switch is not set at all.
pub fn switched(variables: &Variables) -> Option<String> {
    variables(SCRATCH_PC_ENV).map(|value| sanitise(&value.to_string_lossy()))
}

/// The run name made of ASCII letters, digits, `-` and `_` only (anything else becomes `_`), at most [`MAX_RUN`]
/// characters, [`UNNAMED`] when nothing is left.
pub fn sanitise(text: &str) -> String {
    let kept: String = text
        .chars()
        .take(MAX_RUN)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if kept.is_empty() {
        UNNAMED.to_owned()
    } else {
        kept
    }
}
