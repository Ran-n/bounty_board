/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.492474
+ Revised: 	2026/12/15 20:49:51.492474
*/

//! The world the download tests run in: a local release server with version 0.17.0's three files, signed with
//! the test key, and a downloader that trusts it.

use super::{
    client,
    server::{Reply, Server},
};
use crate::files::HttpDownloader;
use bounty_board_core::StopSignal;
use bounty_board_update::{
    Release, UpdateDownloader, UpdateError, Version, Watch, names,
    signature::{hashes::hashes_of, minisign, test_keys},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) const B3: &str = "/download/v0.17.0/build.b3";
pub(crate) const SIG: &str = "/download/v0.17.0/build.minisig";
pub(crate) const BUILD: &str = "/download/v0.17.0/build.exe";

/// A small Windows program, as far as the download can tell.
pub(crate) fn program() -> Vec<u8> {
    let mut bytes = b"MZ".to_vec();
    bytes.extend((0..5000_u32).map(|i| (i % 251) as u8));
    bytes
}

/// The `.b3` file as the release workflow writes it (`b3sum`'s format).
pub(crate) fn checksum(content: &[u8]) -> String {
    let name = names::asset_name("0.17.0", names::TARGET);
    format!("{}  {name}\n", blake3::hash(content).to_hex())
}

/// The `.minisig` the release key writes for the build whose `.b3` is `b3_text`, over `content`'s bytes.
pub(crate) fn signed_with(secret: &str, b3_text: &str, content: &[u8]) -> String {
    let digest = b3_text.split_whitespace().next().unwrap_or_default();
    let asset = names::asset_name("0.17.0", names::TARGET);
    let comment = minisign::comment("0.17.0", &asset, digest);
    minisign::sign(secret, &comment, &hashes_of(content).prehash).unwrap()
}

pub(crate) fn signed(b3_text: &str, content: &[u8]) -> String {
    signed_with(&test_keys().0, b3_text, content)
}

/// A local release server and a downloader that trusts the test key.
pub(crate) struct World {
    pub server: Server,
    pub folder: tempfile::TempDir,
    pub downloader: HttpDownloader,
}

impl World {
    pub fn new() -> Self {
        Self::with(HttpDownloader::new(client(), vec![test_keys().1]))
    }

    pub fn with(downloader: HttpDownloader) -> Self {
        Self {
            server: Server::start(),
            folder: tempfile::tempdir().unwrap(),
            downloader,
        }
    }

    /// Serves the release's three files: the `.minisig` signs the digest the `.b3` holds over `content`.
    pub fn serve(&self, content: &[u8]) -> &Self {
        let b3 = checksum(content);
        self.serve_files(&b3, &signed(&b3, content), Reply::ok(content))
    }

    pub fn serve_files(&self, b3: &str, signature: &str, build: Reply) -> &Self {
        self.server.route(B3, vec![Reply::ok(b3)]);
        self.server.route(SIG, vec![Reply::ok(signature)]);
        self.server.route(BUILD, vec![build]);
        self
    }

    /// Version 0.17.0 with its three files on this server.
    pub fn release(&self) -> Release {
        let mut release = Release::bare(Version::new(0, 17, 0), "https://example.test/v0.17.0");
        release.binary_url = Some(self.server.url(BUILD));
        release.checksum_url = Some(self.server.url(B3));
        release.signature_url = Some(self.server.url(SIG));
        release
    }

    pub fn target(&self) -> PathBuf {
        self.folder.path().join("updates").join("0.17.0")
    }

    pub fn fetch(&self) -> Result<PathBuf, UpdateError> {
        self.fetch_release(&self.release())
    }

    pub fn fetch_release(&self, release: &Release) -> Result<PathBuf, UpdateError> {
        self.fetch_watching(release, &mut |_, _| {}, &StopSignal::new())
    }

    pub fn fetch_watching(
        &self,
        release: &Release,
        progress: &mut dyn FnMut(u64, Option<u64>),
        stop: &StopSignal,
    ) -> Result<PathBuf, UpdateError> {
        let watch = Watch { progress, stop };
        self.downloader.download(release, &self.target(), watch)
    }

    pub fn build_asked(&self) -> bool {
        self.server.asked(BUILD) > 0
    }
}

/// Whether `folder` holds exactly `names`.
pub(crate) fn nothing_but(folder: &Path, names: &[&str]) -> bool {
    let mut found: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    let mut wanted: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    wanted.sort();
    found == wanted
}

/// An address nothing listens on: a port taken and let go at once.
pub(crate) fn offline(path: &str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    format!("http://{address}{path}")
}
