/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:52.304671
+ Revised: 	2026/12/15 20:49:52.304671
*/

//! A program's version resource: `major.minor.patch` as Windows' file properties show it.

use crate::registry::wide;
use std::{ffi::c_void, path::Path, ptr};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

const TARGET: &str = "bounty_board::packaged";

/// The fixed part of a version resource: the file version's two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileVersion {
    pub most: u32,
    pub least: u32,
}

/// The three calls that read a version resource, behind a trait so a test can fail each.
pub trait VersionApi {
    /// The resource's size, or Windows' error code.
    fn size(&self, path: &Path) -> Result<u32, u32>;
    /// The resource into `data`.
    fn read(&self, path: &Path, data: &mut [u8]) -> bool;
    /// Its fixed file version.
    fn fixed(&self, data: &[u8]) -> Option<FileVersion>;
}

/// The real calls.
pub struct SystemVersionApi;

impl VersionApi for SystemVersionApi {
    fn size(&self, path: &Path) -> Result<u32, u32> {
        let name = wide(&path.to_string_lossy());
        // SAFETY: the name is NUL-ended; the handle out-parameter may be null.
        let size = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), ptr::null_mut()) };
        if size == 0 {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32);
        }
        Ok(size)
    }

    fn read(&self, path: &Path, data: &mut [u8]) -> bool {
        let name = wide(&path.to_string_lossy());
        // A resource is far below 4 GiB; were it not, the call is told less than the buffer holds.
        let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
        // SAFETY: the name is NUL-ended and `data` holds at least `length` bytes.
        unsafe { GetFileVersionInfoW(name.as_ptr(), 0, length, data.as_mut_ptr().cast()) != 0 }
    }

    fn fixed(&self, data: &[u8]) -> Option<FileVersion> {
        let mut info: *mut c_void = ptr::null_mut();
        let mut length = 0_u32;
        let root = wide("\\");
        // SAFETY: `data` is a version resource GetFileVersionInfoW filled; `info` points into it afterwards.
        let found =
            unsafe { VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut info, &mut length) };
        if found == 0 || length < 16 || info.is_null() {
            return None;
        }
        // SAFETY: a VS_FIXEDFILEINFO is at least 16 bytes long; its file version follows the signature and the
        // structure version, as two u32s.
        let words = unsafe { std::slice::from_raw_parts(info.cast::<u32>(), 4) };
        Some(FileVersion {
            most: words[2],
            least: words[3],
        })
    }
}

/// `major.minor.patch` from `path`'s version resource; `None` (logged) when it has none.
pub fn file_version(path: &Path) -> Option<String> {
    file_version_with(&SystemVersionApi, path)
}

pub fn file_version_with(api: &dyn VersionApi, path: &Path) -> Option<String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let size = match api.size(path) {
        Ok(size) => size,
        Err(code) => {
            tracing::warn!(target: TARGET, "{name} has no version resource (error {code})");
            return None;
        }
    };
    let mut data = vec![0_u8; size as usize];
    if !api.read(path, &mut data) {
        tracing::warn!(target: TARGET, "could not read the version of {name}");
        return None;
    }
    let Some(fixed) = api.fixed(&data) else {
        tracing::warn!(target: TARGET, "{name} has no fixed version information");
        return None;
    };
    Some(format!(
        "{}.{}.{}",
        fixed.most >> 16,
        fixed.most & 0xFFFF,
        fixed.least >> 16
    ))
}
