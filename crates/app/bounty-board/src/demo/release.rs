/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:29.384132
+ Revised: 	2026/12/21 09:00:27.685170
*/

//! The demo's new version: its build, `.b3` and `.minisig` as a release carries them, signed with the tests' own
//! throwaway key, and downloaded by the app's own [`VerifiedDownloader`], which proves them as it would a real one.
//! So a build signed by another key, or one that isn't what its `.b3` says, is refused the same way.

use bounty_board_update::{
    UpdateDownloader, VerifiedDownloader,
    download::{Body, FetchError, ReleaseFiles},
    names,
    signature::{generate, hashes::hashes_of, minisign, test_keys},
};

/// What the downloaded build holds: a Windows program, as far as the download can tell.
pub const BUILD: &[u8] = b"MZ new";

/// How the release's files are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signer {
    /// The tests' key, which the demo trusts.
    Trusted,
    /// A key the demo doesn't know.
    Another,
    /// The tests' key, over a build other than the one served: the download is damaged.
    Damaged,
}

/// The three files of `version`'s release.
pub struct DemoFiles {
    build: Vec<u8>,
    b3: String,
    signature: String,
}

impl DemoFiles {
    pub fn new(version: &str, signer: Signer) -> Self {
        let asset = names::asset_name(version, names::TARGET);
        let signed = match signer {
            Signer::Damaged => b"MZ another".as_slice(),
            Signer::Trusted | Signer::Another => BUILD,
        };
        let hashes = hashes_of(signed);
        let secret = match signer {
            Signer::Another => generate().unwrap_or_default(),
            Signer::Trusted | Signer::Damaged => test_keys().0,
        };
        let comment = minisign::comment(version, &asset, &hashes.checksum);
        let signature = minisign::sign(&secret, &comment, &hashes.prehash);
        Self {
            build: BUILD.to_vec(),
            b3: format!("{}  {asset}\n", hashes.checksum),
            signature: signature.unwrap_or_else(|error| format!("unsigned: {error}")),
        }
    }
}

impl ReleaseFiles for DemoFiles {
    fn open(&self, url: &str) -> Result<Body, FetchError> {
        let bytes = if url.ends_with(".b3") {
            self.b3.as_bytes().to_vec()
        } else if url.ends_with(".minisig") {
            self.signature.as_bytes().to_vec()
        } else {
            self.build.clone()
        };
        Ok(Body {
            length: Some(bytes.len() as u64),
            reader: Box::new(std::io::Cursor::new(bytes)),
        })
    }

    fn shown(&self, url: &str) -> String {
        url.to_owned()
    }
}

/// The demo's downloader: it trusts the tests' key alone.
pub fn downloader(version: &str, signer: Signer) -> impl UpdateDownloader {
    VerifiedDownloader::new(DemoFiles::new(version, signer), vec![test_keys().1])
}

#[cfg(test)]
mod tests {
    use super::{BUILD, DemoFiles, Signer, downloader};
    use crate::demo::web::NEW_VERSION;
    use bounty_board_core::StopSignal;
    use bounty_board_update::{
        UpdateDownloader, UpdateProblem, VerifiedDownloader, Watch, signature::test_keys,
        testing::release,
    };
    use std::path::Path;

    fn fetch(
        downloader: &dyn UpdateDownloader,
        target: &Path,
    ) -> Result<std::path::PathBuf, bounty_board_update::UpdateError> {
        let watch = Watch {
            progress: &mut |_, _| {},
            stop: &StopSignal::new(),
        };
        downloader.download(&release(NEW_VERSION), target, watch)
    }

    #[test]
    fn test_the_fake_release_downloads_when_the_harness_key_signed_it() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let target = folder.path().join(NEW_VERSION);
        let kept = fetch(&downloader(NEW_VERSION, Signer::Trusted), &target).expect("downloaded");
        assert_eq!(std::fs::read(kept).expect("the build"), BUILD);
    }

    #[test]
    fn test_a_fake_release_signed_by_another_key_is_refused_before_anything_is_unpacked() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let target = folder.path().join(NEW_VERSION);
        let files = DemoFiles::new(NEW_VERSION, Signer::Another);
        let refused = fetch(
            &VerifiedDownloader::new(files, vec![test_keys().1]),
            &target,
        );
        assert_eq!(
            refused.expect_err("refused").problem,
            UpdateProblem::Unsigned
        );
        assert!(!target.exists());
    }

    #[test]
    fn unit_a_build_that_isnt_what_its_proof_says_is_damaged() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let target = folder.path().join(NEW_VERSION);
        let refused = fetch(&downloader(NEW_VERSION, Signer::Damaged), &target);
        assert_eq!(
            refused.expect_err("refused").problem,
            UpdateProblem::Damaged
        );
        assert!(
            !target.join(bounty_board_update::names::EXECUTABLE).exists(),
            "nothing kept"
        );
    }
}
