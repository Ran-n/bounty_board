/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:16.603022
+ Revised: 	2026/12/23 21:55:14.547355
*/

//! The licences of others' work the app is built with (the icon font, the flags, the places, the maps and every
//! library), as one text file: About's small link writes it in the data folder and opens it in the user's own text
//! editor. The texts ship with the app, as they ask, and take no room in it: they run to over half a megabyte.

mod written;

use crate::Services;
use bounty_board_core::failures::os_failure_text;
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    background::{self, Failures, Job},
    messages,
};
use gpui::Context;
use std::{fs, sync::Arc};
pub(crate) use written::{Works, works};

const OSM_COPYRIGHT: &str = "https://www.openstreetmap.org/copyright";
const ESRI_TERMS: &str = "https://www.esri.com/en-us/legal/terms/full-master-agreement";
const ESRI: &str = "Esri, HERE, Garmin and the GIS user community";
const FLAGS: &str = "https://flagcdn.com";
/// The file's name in the data folder; written anew each time, so it is this version's and in the language in use.
pub(crate) const FILE: &str = "third-party-licences.txt";
const THREAD: &str = "bounty-board-open-licences";
/// Between two works, so each is found by eye in a plain text.
const RULE: &str =
    "\n\n--------------------------------------------------------------------------------\n\n";

/// The whole file: what isn't a library first, then every library, each with its licences.
pub(crate) fn text(works: &Works) -> String {
    let maps = t_with("settings.licences.maps", &[("source", &ESRI)]);
    let sources = [
        (t("settings.licences.flags"), FLAGS),
        (t("settings.licences.places"), OSM_COPYRIGHT),
        (maps, ESRI_TERMS),
    ];
    let sources = sources.map(|(said, terms)| format!("{said}\n{terms}"));
    let libraries = t_with(
        "settings.licences.libraries",
        &[("count", &works.libraries.len())],
    );
    let mut parts = vec![
        t("settings.licences.third_party"),
        sources.join("\n\n"),
        format!("{}\n\n{}", t("settings.licences.icons"), works.font()),
        libraries,
    ];
    parts.extend(works.libraries.iter().map(|library| {
        let names = library.licence_names();
        format!("{library} · {names}\n\n{}", works.licences_of(library))
    }));
    let whole = parts.join(RULE) + "\n";
    whole.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Opens the file, one at a time.
pub(crate) struct Licences {
    services: Services,
    opening: bool,
}

impl Licences {
    pub fn new(services: Services) -> Self {
        Self {
            services,
            opening: false,
        }
    }

    /// Write the file and have Windows open it; a second click meanwhile does nothing.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.opening, true) {
            return;
        }
        let path = self.services.folders.data.join(FILE);
        let opener = Arc::clone(&self.services.opener);
        let what = format!("opening {}", path.display());
        background::run(
            Job::new(THREAD).label(what).failures(Failures::Bugs),
            cx,
            move || {
                fs::write(&path, text(works()))?;
                opener.open(&path)
            },
            |licences, opened, cx| {
                licences.opening = false;
                let Err(failed) = opened else { return };
                let told = failed.text(|error| {
                    t_with(
                        "settings.licences.failed",
                        &[("error", &os_failure_text(error))],
                    )
                });
                messages::error(told, cx);
            },
        );
    }

    #[cfg(feature = "test-driver")]
    pub fn told(&self) -> serde_json::Value {
        serde_json::json!({ "opening": self.opening })
    }
}
