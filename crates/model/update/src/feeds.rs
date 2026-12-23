/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.010746
+ Revised: 	2026/12/15 20:49:48.010746
*/

//! Every forge asked at once (GitHub first, then GitLab), so a slow one costs only its own timeout and one that
//! hides a release (or can't answer) doesn't hide it from the app. The newest version any of them reports is the
//! one considered; on a tie the earlier forge's files are used. A forge that fails is ignored while another
//! answers; only when all fail is the check failed, with each one's reason in order.

use crate::{ports::ReleaseFeed, release::Release};
use bounty_board_core::SourceError;
use std::thread;

const TARGET: &str = "bounty_board::update";
/// The name the checks' threads start with, followed by the forge's.
pub const CHECK_THREAD: &str = "bounty-board-update-";

/// The forges together, as one [`ReleaseFeed`].
pub struct Forges {
    feeds: Vec<Box<dyn ReleaseFeed>>,
}

impl Forges {
    /// The forges in the order they are trusted on a tie.
    pub fn new(feeds: Vec<Box<dyn ReleaseFeed>>) -> Self {
        Self { feeds }
    }
}

impl ReleaseFeed for Forges {
    fn name(&self) -> &'static str {
        "releases"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        let answers = ask_all(&self.feeds);
        let mut newest: Option<Release> = None;
        let mut failures = Vec::new();
        for (feed, answer) in self.feeds.iter().zip(answers) {
            match answer {
                Ok(release) => {
                    tracing::debug!(target: TARGET, "{}: latest release {}", feed.name(), release.version);
                    newest = Some(newer_of(newest, release));
                }
                Err(error) => {
                    tracing::debug!(target: TARGET, "{}: {error}", feed.name());
                    failures.push((feed.name(), error));
                }
            }
        }
        newest.ok_or_else(|| all_failed(failures))
    }
}

/// The later of the two releases; on a tie the one already held (from the earlier forge) stays.
fn newer_of(held: Option<Release>, candidate: Release) -> Release {
    match held {
        Some(held) if held.version >= candidate.version => held,
        _ => candidate,
    }
}

/// Every forge's reason in one error: a layout one when each of them answered with something unreadable, an
/// unreachable one otherwise.
fn all_failed(failures: Vec<(&'static str, SourceError)>) -> SourceError {
    let layout = !failures.is_empty()
        && failures
            .iter()
            .all(|(_, error)| matches!(error, SourceError::Layout(_)));
    let text = failures
        .iter()
        .map(|(name, error)| format!("{name}: {error}"))
        .collect::<Vec<_>>()
        .join("; ");
    if layout {
        SourceError::Layout(text)
    } else {
        SourceError::Unreachable(text)
    }
}

/// Each forge's answer, asked on threads of their own at the same time; a forge whose thread fails counts as
/// unreachable.
fn ask_all(feeds: &[Box<dyn ReleaseFeed>]) -> Vec<Result<Release, SourceError>> {
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    thread::scope(|scope| {
        let asked: Vec<_> = feeds
            .iter()
            .map(|feed| {
                let dispatch = dispatch.clone();
                thread::Builder::new()
                    .name(format!("{CHECK_THREAD}{}", feed.name().to_lowercase()))
                    .spawn_scoped(scope, move || {
                        tracing::dispatcher::with_default(&dispatch, || feed.latest())
                    })
            })
            .collect();
        asked
            .into_iter()
            .zip(feeds)
            .map(|(started, feed)| match started {
                Ok(handle) => handle.join().unwrap_or_else(|payload| {
                    Err(crashed(feed.name(), &panic_text(payload.as_ref())))
                }),
                Err(error) => Err(crashed(feed.name(), &error.to_string())),
            })
            .collect()
    })
}

fn crashed(name: &str, why: &str) -> SourceError {
    tracing::error!(target: TARGET, "asking {name} for the latest release failed: {why}");
    SourceError::Unreachable(format!("the check stopped on an error ({why})"))
}

/// A panic's message, as far as it has one.
pub(crate) fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".to_owned())
}
