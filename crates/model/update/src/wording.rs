/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:50.724139
+ Revised: 	2026/12/15 20:49:50.724139
*/

//! An install's problem in words for the user, in the language in use (`settings.updates.problem.*`).

use crate::ports::UpdateProblem;
use bounty_board_i18n::Translator;
use std::path::Path;

/// What went wrong, for the user; `folder` fills the app folder that can't be written (`NotWritable`).
pub fn problem_text(problem: UpdateProblem, folder: Option<&Path>) -> String {
    problem_text_in(bounty_board_i18n::shared(), problem, folder)
}

/// [`problem_text`] in `translator`'s language.
pub fn problem_text_in(
    translator: &Translator,
    problem: UpdateProblem,
    folder: Option<&Path>,
) -> String {
    let shown = folder
        .map(Path::display)
        .map(|folder| folder.to_string())
        .unwrap_or_default();
    translator.t(&problem.key(), &[("folder", &shown)])
}
