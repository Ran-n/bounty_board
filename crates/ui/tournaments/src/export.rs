/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:09.482239
+ Revised: 	2026/12/21 02:15:09.482239
*/

//! Saving tournaments as an `.ics` file the user picks: the listed ones ("Export .ics") or one card's ("Add to
//! calendar"). Which go in it and what the file is called is `bounty_board_events::tournament_list`'s; the dialog is
//! the system's own; the calendar is built and written on a worker, and the window says how it went.

use crate::TournamentsTab;
use bounty_board_check::RegionalView;
use bounty_board_core::failures::os_failure_text;
use bounty_board_events::{calendar::CalendarError, tournament_list::CalendarExport};
use bounty_board_i18n::{t, t_with, tn};
use bounty_board_ui_shared::{
    background::{self, Job, JobError},
    messages, pick,
};
use gpui::Context;
use std::{fmt, fs, io, path::PathBuf, sync::Arc};

const TARGET: &str = "bounty_board::calendar_export";
const WRITE_THREAD: &str = "bounty-board-calendar-write";

/// Why the file was not written.
#[derive(Debug)]
pub(crate) enum WriteError {
    /// Windows refused the file: foreseen, said in words.
    File(io::Error),
    /// The calendar could not be built: a bug, logged in full where it happened.
    Calendar(CalendarError),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(f, "{error}"),
            Self::Calendar(error) => write!(f, "{error}"),
        }
    }
}

impl TournamentsTab {
    /// Ask where to save the dated ones of `views`; with none, say so without asking.
    pub(crate) fn export(&mut self, views: Vec<RegionalView>, cx: &mut Context<Self>) {
        let export = CalendarExport::of(views, |view| view.span.is_some());
        if export.is_empty() {
            messages::error(t("calendar.nothing"), cx);
            return;
        }
        let dated = export.dated;
        pick::save_file(export.file_name, cx, move |tab, target, cx| {
            tab.write_calendar(dated, target, cx);
        });
    }

    /// Build the calendar of `dated` and write it at `target`, away from the window.
    fn write_calendar(
        &mut self,
        dated: Vec<RegionalView>,
        target: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let data = Arc::clone(&self.services.data);
        let job = Job::new(WRITE_THREAD).label(format!("writing {}", target.display()));
        let name = target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let count = dated.len();
        let work = move || {
            let calendar = data.calendar(&dated).map_err(|error| {
                tracing::error!(target: TARGET, "the calendar of {count} tournament(s) can't be built: {error}");
                WriteError::Calendar(error)
            })?;
            // Written as it is: its lines end in CRLF already, as iCalendar wants.
            fs::write(&target, calendar).map_err(WriteError::File)?;
            Ok::<_, WriteError>(target)
        };
        background::run(job, cx, work, move |_, written, cx| {
            let told = match written {
                Ok(target) => {
                    tracing::info!(target: TARGET, "exported {count} regional(s) to {}", target.display());
                    let events = tn(
                        "count.events",
                        i64::try_from(count).unwrap_or(i64::MAX),
                        &[],
                    );
                    Ok(t_with(
                        "calendar.saved",
                        &[("events", &events), ("name", &name)],
                    ))
                }
                Err(failed) => Err(why(&failed, &name)),
            };
            messages::outcome(told, cx);
        });
    }
}

/// Why the file was not written, in words: what Windows refused, or else that the app itself failed.
fn why(failed: &JobError<WriteError>, name: &str) -> String {
    match failed {
        JobError::Expected(WriteError::File(error)) => t_with(
            "calendar.save_failed",
            &[("name", &name), ("error", &os_failure_text(error))],
        ),
        JobError::Expected(WriteError::Calendar(_)) | JobError::Bug => t("failure.bug"),
    }
}
