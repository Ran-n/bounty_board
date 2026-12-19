/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:49.579089
+ Revised: 	2026/12/15 20:49:49.579089
*/

//! Every forge asked at once: the newest wins, a tie goes to the first, one forge down is ignored, both down
//! report both reasons (the in-app updater standard's check rules).

use crate::{
    feeds::{CHECK_THREAD, Forges},
    ports::ReleaseFeed,
    release::Release,
    testing::{FakeReleaseFeed, Files, Gate, release, release_with},
};
use bounty_board_core::SourceError;
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

fn forge(name: &'static str, result: Result<Release, SourceError>) -> Box<dyn ReleaseFeed> {
    let mut feed = FakeReleaseFeed::new(result);
    feed.name = name;
    Box::new(feed)
}

fn down(text: &str) -> SourceError {
    SourceError::Unreachable(text.to_owned())
}

#[test]
fn test_the_newest_release_either_forge_reports_wins() {
    for (github, gitlab) in [("1.2.0", "1.3.0"), ("1.3.0", "1.2.0")] {
        let forges = Forges::new(vec![
            forge("GitHub", Ok(release(github))),
            forge("GitLab", Ok(release(gitlab))),
        ]);
        assert_eq!(forges.latest().unwrap().version.to_string(), "1.3.0");
    }
}

#[test]
fn test_on_a_tie_the_first_forges_files_are_used() {
    let unsigned = release_with("1.3.0", Files::None);
    let forges = Forges::new(vec![
        forge("GitHub", Ok(unsigned.clone())),
        forge("GitLab", Ok(release("1.3.0"))),
    ]);
    assert_eq!(forges.latest().unwrap(), unsigned);
}

#[test]
fn test_one_forge_down_is_ignored_either_way() {
    for down_first in [true, false] {
        let (first, second) = if down_first {
            (Err(down("offline")), Ok(release("1.3.0")))
        } else {
            (Ok(release("1.3.0")), Err(down("offline")))
        };
        let forges = Forges::new(vec![forge("GitHub", first), forge("GitLab", second)]);
        assert_eq!(forges.latest().unwrap().version.to_string(), "1.3.0");
    }
}

#[test]
fn test_both_down_report_both_reasons_in_order() {
    let forges = Forges::new(vec![
        forge("GitHub", Err(down("the server answered 429"))),
        forge("GitLab", Err(SourceError::Layout("no tag".to_owned()))),
    ]);
    let error = forges.latest().unwrap_err();
    assert!(matches!(error, SourceError::Unreachable(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "GitHub: the server answered 429; GitLab: no tag"
    );
}

#[test]
fn test_both_unreadable_is_a_layout_failure() {
    let forges = Forges::new(vec![
        forge("GitHub", Err(SourceError::Layout("no tag".to_owned()))),
        forge("GitLab", Err(SourceError::Layout("bad JSON".to_owned()))),
    ]);
    assert!(matches!(forges.latest(), Err(SourceError::Layout(_))));
    let none = Forges::new(Vec::new()).latest().unwrap_err();
    assert!(
        matches!(none, SourceError::Unreachable(_)),
        "no forge at all: {none:?}"
    );
}

/// A forge that waits at a gate, and records the thread it was asked on.
struct Slow {
    gate: Gate,
    threads: Arc<Mutex<Vec<String>>>,
}

impl ReleaseFeed for Slow {
    fn name(&self) -> &'static str {
        "GitHub"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        self.threads
            .lock()
            .unwrap()
            .push(thread::current().name().unwrap_or_default().to_owned());
        self.gate.wait(Duration::from_secs(5));
        Ok(release("1.2.0"))
    }
}

#[test]
fn test_both_forges_are_asked_at_the_same_time_on_threads_of_their_own() {
    let (first, second) = (Gate::default(), Gate::default());
    let threads = Arc::new(Mutex::new(Vec::new()));
    let feeds: Vec<Box<dyn ReleaseFeed>> = vec![
        Box::new(Slow {
            gate: first.clone(),
            threads: threads.clone(),
        }),
        Box::new(Slow {
            gate: second.clone(),
            threads: threads.clone(),
        }),
    ];
    let opener = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        first.open();
        second.open();
    });
    let started = Instant::now();
    assert!(Forges::new(feeds).latest().is_ok());
    opener.join().unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "neither waited for the other"
    );
    let threads = threads.lock().unwrap();
    assert_eq!(threads.len(), 2);
    assert!(
        threads
            .iter()
            .all(|name| name == &format!("{CHECK_THREAD}github")),
        "{threads:?}"
    );
}

/// A forge whose read is a bug.
struct Broken;

impl ReleaseFeed for Broken {
    fn name(&self) -> &'static str {
        "GitLab"
    }

    fn latest(&self) -> Result<Release, SourceError> {
        panic!("a bug in the GitLab reader")
    }
}

#[test]
fn test_a_forge_that_crashes_counts_as_down() {
    let forges = Forges::new(vec![
        forge("GitHub", Ok(release("1.2.0"))),
        Box::new(Broken),
    ]);
    assert_eq!(forges.latest().unwrap().version.to_string(), "1.2.0");
    let alone = Forges::new(vec![Box::new(Broken)]).latest().unwrap_err();
    assert!(
        alone.to_string().contains("a bug in the GitLab reader"),
        "{alone}"
    );
    assert_eq!(Forges::new(Vec::new()).name(), "releases");
}
