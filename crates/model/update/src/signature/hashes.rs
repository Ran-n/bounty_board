/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:48.798043
+ Revised: 	2026/12/15 20:49:48.798043
*/

//! The two hashes of a release file, taken in one pass over its bytes.

use blake2::{Blake2b512, Digest};

/// The BLAKE2b-512 hash of a file: what a minisign signature is made over.
pub type Prehash = [u8; 64];

/// Both hashes of one file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hashes {
    /// BLAKE3, in lowercase hex: what the `.b3` file holds.
    pub checksum: String,
    /// BLAKE2b-512: what the `.minisig` signature covers.
    pub prehash: Prehash,
}

/// Hashes a file as its bytes go by. It is a [`std::io::Write`], so `std::io::copy` fills it.
#[derive(Default)]
pub struct FileHasher {
    blake3: blake3::Hasher,
    blake2: Blake2b512,
}

impl FileHasher {
    pub fn update(&mut self, bytes: &[u8]) {
        self.blake3.update(bytes);
        self.blake2.update(bytes);
    }

    pub fn finish(self) -> Hashes {
        Hashes {
            checksum: self.blake3.finalize().to_hex().to_string(),
            prehash: self.blake2.finalize().into(),
        }
    }
}

impl std::io::Write for FileHasher {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Both hashes of `bytes` held in memory.
pub fn hashes_of(bytes: &[u8]) -> Hashes {
    let mut hasher = FileHasher::default();
    hasher.update(bytes);
    hasher.finish()
}
