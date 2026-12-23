/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.622319
+ Revised: 	2026/12/15 20:49:51.622319
*/

//! A body shorter than the length it declares: the download is refused as cut short. ureq itself stops a short
//! HTTP answer, so the files here come from memory and only say they are longer.

use super::release_world::{checksum, signed};
use bounty_board_core::StopSignal;
use bounty_board_update::{
    Body, FetchError, ReleaseFiles, UpdateDownloader, UpdateProblem, VerifiedDownloader, Watch,
    signature::test_keys, testing::release,
};

/// A release's files in memory; the build says it is longer than it is.
struct ShortFiles {
    build: Vec<u8>,
}

impl ReleaseFiles for ShortFiles {
    fn open(&self, url: &str) -> Result<Body, FetchError> {
        let b3 = checksum(&self.build);
        let (text, length) = match url {
            url if url.ends_with(".b3") => (b3.into_bytes(), None),
            url if url.ends_with(".minisig") => (signed(&b3, &self.build).into_bytes(), None),
            _ => (self.build.clone(), Some(self.build.len() as u64 + 10)),
        };
        Ok(Body {
            length,
            reader: Box::new(std::io::Cursor::new(text)),
        })
    }

    fn shown(&self, url: &str) -> String {
        url.to_owned()
    }
}

#[test]
fn unit_a_body_shorter_than_it_says_is_cut_short() {
    let downloader = VerifiedDownloader::new(
        ShortFiles {
            build: b"MZ build".to_vec(),
        },
        vec![test_keys().1],
    );
    assert_eq!(downloader.files().build, b"MZ build");
    assert_eq!(downloader.files().shown("u"), "u");
    let folder = tempfile::tempdir().unwrap();
    let stop = StopSignal::new();
    let watch = Watch {
        progress: &mut |_, _| {},
        stop: &stop,
    };
    let error = downloader
        .download(&release("0.17.0"), folder.path(), watch)
        .unwrap_err();
    assert_eq!(error.problem, UpdateProblem::Unreachable);
    assert!(
        error.detail.contains("cut short at 8 of 18 bytes"),
        "{error}"
    );
}
