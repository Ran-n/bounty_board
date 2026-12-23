/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 11:46:55.009058
+ Revised: 	2026/12/22 11:46:55.009058
*/

//! The web windows follow the proxy variables, as the app's client does: the real page reader's process, started
//! with `HTTPS_PROXY` naming a recorder on 127.0.0.1, sends its page's request there (`docs/design-decisions.md`, "The
//! web windows follow the proxy variables"). The page's host is a `.test` name, which no DNS answers: were the
//! variable not followed, the window would reach nothing at all.

use super::real_windows::{one_at_a_time, released, window_program};
use crate::child::view::{Showing, WindowSpec};
use crate::engine::{WRY_SWITCHES, switches};
use crate::process::{Spawner, WindowChild, command_of, started};
use crate::{PageWindow, ReaderOptions};
use bounty_board_entries::Area;
use bounty_board_http::testing::{Reply, Server};
use bounty_board_http::{BrowserRoute, NO_PROXY_VARIABLES, PROXY_VARIABLES};
use bounty_board_official_site::Browser;
use std::fs::File;
use std::io;
use std::sync::Arc;
use std::time::Duration;

const PAGE: &str = "http://shop.test/e/200848";
const ANSWER: &str = "<html><body><p>Through the proxy</p></body></html>";

/// Starts windows as the app does, with only `proxy` in `HTTPS_PROXY` of the proxy variables.
struct ThroughProxy(String);

impl Spawner for ThroughProxy {
    fn spawn(&self, command: &[String], log: File) -> io::Result<Box<dyn WindowChild>> {
        let mut start = command_of(command, log)?;
        for name in PROXY_VARIABLES.iter().chain(&NO_PROXY_VARIABLES) {
            start.env_remove(name);
        }
        start.env("HTTPS_PROXY", &self.0);
        started(start)
    }
}

/// The trial on a copy of the user's data: the page window and the TCG+ window went the system's way whatever the
/// proxy variables said, while the app's client followed them.
#[test]
fn regression_the_page_window_sends_its_request_to_the_proxy_the_variables_name() {
    let _one = one_at_a_time();
    let folder = tempfile::tempdir().expect("a scratch folder");
    let recorder = Server::start(|_| Reply::page(ANSWER));
    let program = window_program();
    let reader = PageWindow::new(
        Arc::new(move || vec![program.clone(), crate::child::READ_PAGE.to_owned()]),
        folder.path().join("profile"),
        folder.path().join("page-window.log"),
    )
    .with_options(ReaderOptions {
        spawner: Arc::new(ThroughProxy(recorder.origin())),
        poll: Duration::from_millis(50),
        local_only: false,
        ..ReaderOptions::default()
    });
    let page = reader.read(PAGE);
    let asked: Vec<(String, String)> = recorder
        .requests()
        .iter()
        .map(|seen| (seen.host.clone(), seen.target.clone()))
        .collect();
    assert!(
        page.as_deref()
            .is_ok_and(|page| page.contains("Through the proxy")),
        "{page:?} {asked:?}"
    );
    let through =
        |(host, target): &(String, String)| host == "shop.test" && target.ends_with("/e/200848");
    assert!(asked.iter().any(through), "{asked:?}");
    released(folder);
}

fn spec() -> WindowSpec {
    WindowSpec {
        title: "proxied".to_owned(),
        html: None,
        url: Some(PAGE.to_owned()),
        area: Area::new(0, 0, 400, 300),
        frameless: true,
        showing: Showing::Cloaked,
        background: "#32302f".to_owned(),
        storage: std::path::PathBuf::from("profile"),
        on_load: None,
        local_only: false,
    }
}

#[test]
fn unit_the_engines_switches_are_wrys_own_and_the_way_out() {
    let proxied = BrowserRoute::from_variables(|name| {
        (name == "HTTPS_PROXY").then(|| "http://p.test:3128".to_owned())
    });
    assert_eq!(switches(&spec(), &BrowserRoute::System), WRY_SWITCHES);
    assert_eq!(
        switches(&spec(), &proxied),
        format!(
            "{WRY_SWITCHES} --proxy-server=http://p.test:3128 \
             --force-webrtc-ip-handling-policy=disable_non_proxied_udp"
        )
    );
    let local_only = WindowSpec {
        local_only: true,
        ..spec()
    };
    assert_eq!(
        switches(&local_only, &proxied),
        format!("{WRY_SWITCHES} --proxy-server=http://127.0.0.1:9"),
        "a local-only window refuses everything off this computer, whatever the variables say"
    );
}
