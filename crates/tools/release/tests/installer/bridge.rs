/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 21:25:05.554039
+ Revised: 	2026/12/23 15:00:26.408997
*/

//! A real 0.19 copy updating itself to this app through the bridge (docs/rust-rewrite.md, "Bridge from the Python
//! updater"). Installed by its own installer under the test-only names (`zero_nineteen.rs`), its feed pointed at a fake
//! on this computer (`BOUNTY_BOARD_RELEASES_URL`; only 127.0.0.1 gets past the dead proxy) that serves the bridge zip
//! `bounty-board-package build` made (named in `BOUNTY_BOARD_BRIDGE_TEST_ZIP`), its `.b3` and its `.sig` signed with
//! the test key that 0.19 build trusts, the copy checks, downloads, checks the signature, unpacks and starts its update
//! helper, as Install and then Restart to update do. The helper, this app's `pythonw.exe`, swaps the install's app
//! folder and starts this app on the same data folder, which takes it over. Opt-in, as `zero_nineteen.rs`'s.

use super::{
    folders::Folders,
    logged,
    processes::Leftovers,
    support::{fresh, tree, uninstall, uninstall_values},
    zero_nineteen::installed_0_19,
};
use bounty_board_release::bridge::{BridgeVerifier, signature_file};
use bounty_board_update::signature::{decode, test_keys};
use bounty_board_windows::update::previous_of;
use ed25519_dalek::SigningKey;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

/// The version the fake feed offers: 0.19 reads only `major.minor.patch`.
const OFFERED: &str = env!("CARGO_PKG_VERSION");
const ZIP: &str = concat!("bounty-board-", env!("CARGO_PKG_VERSION"), "-windows.zip");
/// What this app's first start after the update logs once it deleted the 0.19 folder kept aside.
const CLEANED_UP: &str = "app.previous, left by an earlier update";
/// The public half of `test_keys`, as the 0.19 build under test trusts it (`TRUSTED_RELEASE_KEYS`, base64url).
const TEST_PUBLIC: &str = "6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw";

/// A release feed and its files, served on this computer until dropped.
struct Feed {
    port: u16,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    asked: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    serving: Option<JoinHandle<()>>,
}

impl Feed {
    fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let port = listener.local_addr().expect("its address").port();
        let (files, asked, stop) = (
            Arc::default(),
            Arc::default(),
            Arc::new(AtomicBool::new(false)),
        );
        let shared = (Arc::clone(&files), Arc::clone(&asked), Arc::clone(&stop));
        let serving = std::thread::spawn(move || serve(&listener, &shared));
        Self {
            port,
            files,
            asked,
            stop,
            serving: Some(serving),
        }
    }

    fn url(&self, name: &str) -> String {
        format!("http://127.0.0.1:{}/{name}", self.port)
    }

    fn put(&self, name: &str, bytes: Vec<u8>) {
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_owned(), bytes);
    }

    fn asked(&self) -> Vec<String> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        drop(TcpStream::connect((Ipv4Addr::LOCALHOST, self.port))); // wakes the accept up
        if let Some(serving) = self.serving.take() {
            serving.join().expect("the feed ends");
        }
    }
}

type Shared = (
    Arc<Mutex<HashMap<String, Vec<u8>>>>,
    Arc<Mutex<Vec<String>>>,
    Arc<AtomicBool>,
);

/// Answers each request on `listener` with the file it names, or a 404, until stopped.
fn serve(listener: &TcpListener, (files, asked, stop): &Shared) {
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let mut stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                eprintln!("the fake feed couldn't take a connection: {error}");
                continue;
            }
        };
        let name = requested(&stream);
        asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name.clone());
        let file = files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&name)
            .cloned();
        let (status, body) = file.map_or(("404 Not Found", Vec::new()), |body| ("200 OK", body));
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&body))
            .expect("the answer is sent");
    }
}

/// The name of the file a request on `stream` asks for, its headers read past.
fn requested(stream: &TcpStream) -> String {
    let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("the request line");
    let mut header = String::new();
    while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
        header.clear();
    }
    line.split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .trim_start_matches('/')
        .to_owned()
}

/// The bridge zip `BOUNTY_BOARD_BRIDGE_TEST_ZIP` names.
fn bridge_zip() -> Vec<u8> {
    let named = std::env::var_os("BOUNTY_BOARD_BRIDGE_TEST_ZIP")
        .expect("BOUNTY_BOARD_BRIDGE_TEST_ZIP names the bridge zip");
    std::fs::read(PathBuf::from(named)).expect("the bridge zip")
}

/// The feed of a 1.0 release: the bridge zip, its `.b3` (one `b3sum` line) and its `.sig`, signed with the test key.
fn release_of_1_0(feed: &Feed) {
    let zip = bridge_zip();
    let digest = blake3::hash(&zip).to_hex().to_string();
    let seed = decode::<32>(&test_keys().0).expect("the test key");
    let signature = signature_file(&SigningKey::from_bytes(&seed), &digest);
    let verifier = BridgeVerifier::new(&[("t1", TEST_PUBLIC)]).expect("the test key's public half");
    verifier
        .check(&digest, signature.as_bytes())
        .expect("signed as the 0.19 build under test checks it");
    let assets: Vec<_> = [ZIP.to_owned(), format!("{ZIP}.b3"), format!("{ZIP}.sig")]
        .iter()
        .map(|name| serde_json::json!({ "name": name, "browser_download_url": feed.url(name) }))
        .collect();
    let latest = serde_json::json!({ "tag_name": format!("v{OFFERED}"), "html_url": feed.url("release"), "assets": assets });
    feed.put("latest.json", latest.to_string().into_bytes());
    feed.put(
        &format!("{ZIP}.b3"),
        format!("{digest}  {ZIP}\n").into_bytes(),
    );
    feed.put(&format!("{ZIP}.sig"), signature.into_bytes());
    feed.put(ZIP, zip);
}

/// What the 0.19 copy, the helper and this app logged in `log` and asked of `feed` on the way through the bridge.
fn went_through_the_bridge(log: &str, feed: &Feed) {
    let (restarting, updated) = (
        format!("restarting to update to {OFFERED}"),
        format!("updated to {OFFERED}; started"),
    );
    for line in [
        restarting.as_str(),
        "update helper started from",
        updated.as_str(),
        "database taken over",
    ] {
        assert!(log.contains(line), "{line:?} missing:\n{log}");
    }
    let (checksum, signature) = (format!("{ZIP}.b3"), format!("{ZIP}.sig"));
    let asked = ["latest.json", checksum.as_str(), signature.as_str(), ZIP];
    // This app's own update check is off in the 0.x settings; were it on, it would ask the feed again afterwards.
    let first = feed
        .asked()
        .into_iter()
        .take(asked.len())
        .collect::<Vec<_>>();
    assert_eq!(first, asked, "the signature before the zip");
}

#[test]
#[ignore = "needs the 0.19 build in BOUNTY_BOARD_0X_TEST_BUILD and the bridge zip in BOUNTY_BOARD_BRIDGE_TEST_ZIP; shows the app's window"]
fn entry_point_a_0_19_install_updates_itself_through_the_bridge_and_this_app_takes_its_data_over() {
    let fresh = fresh().expect("Inno Setup is installed");
    let (installed, app) = (&fresh.installed, fresh.installed.app());
    let (folders, feed) = (Folders::left_by_0x(), Feed::start());
    let _left = (
        Leftovers(installed.folder.clone()),
        Leftovers(folders.data.clone()),
    );
    release_of_1_0(&feed);
    installed_0_19(&installed.folder, &app);
    let said = folders.run_0x(&app, "update", Some(&feed.url("latest.json")));
    assert_eq!(said["offered"], OFFERED, "{said}");
    assert_eq!(said["restarted"], true, "{said}");
    // This app's first start deletes the 0.19 folder the swap kept aside, in the background: waited for.
    let program = app.join("bounty-board.exe");
    folders.quits_when_its_cross_is_clicked(&program, &[CLEANED_UP]);
    went_through_the_bridge(&folders.log(), &feed);
    assert_eq!(
        tree(&app).keys().collect::<Vec<_>>(),
        ["LICENSE", "bounty-board.exe", "pythonw.exe"]
    );
    assert!(!previous_of(&app).exists(), "the 0.19 folder is deleted");
    assert!(
        installed.folder.join("unins000.exe").is_file(),
        "the uninstaller outlives the swap"
    );
    logged::assert_taken_over(&folders.data);
    uninstall(&installed.folder);
    assert!(uninstall_values().is_none());
}
