//! A file taken away by a person (`capture/file/delete`, doc/scap_core.md#a-capture): into the Recycle
//! Bin on Windows, where it is got back; removed on the other systems, where the screens are a stand-in
//! and the app is developed and tested.

use std::path::Path;

use crate::error::{Result, external};

/// a file taken away; answers whether it went to the Recycle Bin
pub fn file_trash(path: &Path) -> Result<bool> {
    trash_of(path)
}

#[cfg(windows)]
fn trash_of(path: &Path) -> Result<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};
    use windows::core::PCWSTR;
    // the shell takes a whole path, ended by two nulls; ALLOWUNDO: into the Recycle Bin
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let from: Vec<u16> = whole.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0) as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut operation) };
    if code != 0 || operation.fAnyOperationsAborted.as_bool() || path.exists() {
        return Err(external(format!("{} could not be moved to the Recycle Bin (code {code})", path.display())));
    }
    Ok(true)
}

#[cfg(not(windows))]
fn trash_of(path: &Path) -> Result<bool> {
    std::fs::remove_file(path).map_err(|error| external(format!("{} could not be deleted: {error}", path.display())))?;
    Ok(false)
}
