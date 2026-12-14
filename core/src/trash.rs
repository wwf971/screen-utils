//! A file taken away by a person (`capture/file/delete`, doc/scap_core.md#a-capture): into the Recycle
//! Bin on Windows, where it is got back; removed on the other systems, where the screens are a stand-in
//! and the app is developed and tested. rust-common's `common-system`.

use std::path::Path;

use crate::error::Result;

/// a file taken away; answers whether it went to the Recycle Bin
pub fn file_trash(path: &Path) -> Result<bool> {
    Ok(common_system::file_trash(path)?)
}
