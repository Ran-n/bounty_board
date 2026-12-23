/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:45.582840
+ Revised: 	2026/12/23 08:43:47.641655
*/

//! What a person's run reads from the web, all through the one client: the official site, TCG+, Nominatim, the map's
//! tiles and the release feeds, and the hidden page window for ticket pages behind a bot wall.

use super::{Ground, Reach};
use crate::composition::Sources;
use bounty_board_geocode::NominatimGeocoder;
use bounty_board_http::Client;
use bounty_board_map_tiles::EsriTiles;
use bounty_board_official_site::{HttpTicketPages, OfficialSite, SiteClient};
use bounty_board_releases::{
    ForgeFeed, GITHUB_URL, GITLAB_RELEASES_ENV, GITLAB_URL, RELEASES_ENV, forge::chosen_address,
};
use bounty_board_sign_in::{PageWindow, child::READ_PAGE};
use bounty_board_tcg_plus::{TcgPlusEventDetails, TcgPlusEvents};
use bounty_board_update::Forges;
use bounty_board_windows::self_launch::app_argv;
use std::{path::PathBuf, sync::Arc};

/// Where the page window keeps its browser's data, in the data folder.
pub const PAGE_WINDOW_FOLDER: &str = "page_window";
/// Its log, in the log folder.
pub const PAGE_WINDOW_LOG: &str = "page-window.log";
/// Where the map's tiles are kept, in the data folder.
pub const TILES_FOLDER: &str = "map_tiles";

/// Where a web window keeps its data and writes its log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPlaces {
    pub storage: PathBuf,
    pub log_file: PathBuf,
}

/// The page window's places in `ground`'s folder.
pub fn page_window_places(ground: &Ground<'_>) -> WindowPlaces {
    WindowPlaces {
        storage: ground.folder.root().join(PAGE_WINDOW_FOLDER),
        log_file: ground.folder.logs().join(PAGE_WINDOW_LOG),
    }
}

/// The command that starts this app again with `mode` (a web window's process).
pub fn self_command(reach: &Reach, mode: &str) -> Vec<String> {
    app_argv(&reach.packaged, &[mode])
        .into_iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect()
}

/// The hidden window that reads a page behind a bot wall.
pub fn page_window(ground: &Ground<'_>) -> PageWindow {
    let places = page_window_places(ground);
    let reach = ground.reach.clone();
    PageWindow::new(
        Arc::new(move || self_command(&reach, READ_PAGE)),
        places.storage,
        places.log_file,
    )
}

/// The ticket pages, those behind a bot wall read in `window`.
pub fn ticket_pages(client: &Client, window: Arc<PageWindow>) -> HttpTicketPages {
    HttpTicketPages::new(client.clone()).with_browser(window)
}

/// The release feeds' addresses, GitHub's then GitLab's: theirs, or those the variables name.
pub fn release_addresses(reach: &Reach) -> [String; 2] {
    let address = |variable: &str, default: &str| {
        chosen_address(variable, (reach.variables)(variable), default)
    };
    [
        address(RELEASES_ENV, GITHUB_URL),
        address(GITLAB_RELEASES_ENV, GITLAB_URL),
    ]
}

/// Both release feeds, GitHub first, offering the build this copy takes.
pub fn releases(client: &Client, reach: &Reach) -> Forges {
    let [github, gitlab] = release_addresses(reach);
    let build = reach.build();
    Forges::new(vec![
        Box::new(ForgeFeed::github(client.clone(), github).with_build(build)),
        Box::new(ForgeFeed::gitlab(client.clone(), gitlab).with_build(build)),
    ])
}

/// Every source, on `ground`'s client, the ticket pages those given.
pub fn sources(ground: &Ground<'_>, ticket_pages: Arc<HttpTicketPages>) -> Sources {
    let client = &ground.client;
    let site = Arc::new(OfficialSite::new(SiteClient::new(client.clone())));
    let reader = Arc::new(client.clone());
    Sources {
        site: site.clone(),
        products: site,
        ticket_pages,
        store_events: Arc::new(TcgPlusEvents::new(reader.clone())),
        store_details: Arc::new(TcgPlusEventDetails::new(reader)),
        geocoder: Arc::new(NominatimGeocoder::new(client.clone())),
        tiles: Arc::new(EsriTiles::new(
            ground.folder.root().join(TILES_FOLDER),
            client.clone(),
        )),
        releases: Arc::new(releases(client, ground.reach)),
    }
}
