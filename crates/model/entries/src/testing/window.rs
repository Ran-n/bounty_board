/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.672914
+ Revised: 	2026/12/16 03:56:13.024606
*/

//! The TCG+ window (`FakeSignInWindow` of the Python `tests/fakes.py`): `capture` returns `token` (`None` = closed
//! first) or fails with `error`; `visit` records the page, runs `on_visit` (what the user does there) and returns
//! `held` (else the token it got).

use super::locked;
use crate::ports::{Area, SignInWindow, SignInWindowError};
use bounty_board_core::stop::StopSignal;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the fake window does and saw.
pub struct WindowState {
    pub token: Option<String>,
    pub error: Option<SignInWindowError>,
    /// Where each window opened over.
    pub opened: Vec<Option<Area>>,
    pub closed: usize,
    /// When set, the window stays "open" until this signal is set.
    pub hold: Option<StopSignal>,
    /// (token, URL) of each visit.
    pub visits: Vec<(String, String)>,
    pub on_visit: Option<Arc<dyn Fn() + Send + Sync>>,
    pub held: Option<String>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            token: Some("token-1".to_owned()),
            error: None,
            opened: Vec::new(),
            closed: 0,
            hold: None,
            visits: Vec::new(),
            on_visit: None,
            held: None,
        }
    }
}

/// The fake window.
#[derive(Default)]
pub struct FakeSignInWindow {
    pub state: Mutex<WindowState>,
}

impl FakeSignInWindow {
    pub fn with<R>(&self, change: impl FnOnce(&mut WindowState) -> R) -> R {
        change(&mut locked(&self.state))
    }

    fn open(&self, over: Option<Area>) -> Result<(), SignInWindowError> {
        let hold = self.with(|s| {
            s.opened.push(over);
            s.hold.clone()
        });
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(5));
        }
        self.with(|s| s.error.clone()).map_or(Ok(()), Err)
    }
}

impl SignInWindow for FakeSignInWindow {
    fn capture(&self, over: Option<Area>) -> Result<Option<String>, SignInWindowError> {
        self.open(over)?;
        Ok(self.with(|s| s.token.clone()))
    }

    fn visit(
        &self,
        token: &str,
        url: &str,
        over: Option<Area>,
    ) -> Result<Option<String>, SignInWindowError> {
        self.with(|s| s.visits.push((token.to_owned(), url.to_owned())));
        self.open(over)?;
        let on_visit = self.with(|s| s.on_visit.clone());
        if let Some(on_visit) = on_visit {
            on_visit();
        }
        Ok(Some(
            self.with(|s| s.held.clone())
                .unwrap_or_else(|| token.to_owned()),
        ))
    }

    fn close(&self) {
        self.with(|s| s.closed += 1);
    }
}
