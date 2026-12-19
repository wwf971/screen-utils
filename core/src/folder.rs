//! The folders a capture is sent to (doc/scap_core.md#sent-to-a-folder): a folder's folders read from the
//! disk as a person goes through them, and the places a person starts from (the folders sent to
//! lately, the save folder, the usual folders of the account, the drives). Found by words through File
//! Search (`file_search.rs`); gone through here, so a folder File Search does not index is reached too.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::error::{Result, conflict, external, invalid, not_found};

/// how many folders sent to lately are kept
pub const RECENT_COUNT: usize = 12;

/// whether a folder is hidden from a person (a name of a dot elsewhere; the attribute on Windows)
fn is_hidden(path: &Path, name: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM
        let _ = name;
        std::fs::metadata(path).map(|meta| meta.file_attributes() & 0x6 != 0).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        name.starts_with('.')
    }
}

/// a path as a person typed it, made a folder's: `Z:` is `Z:\`
fn path_of(said: &str) -> PathBuf {
    let said = said.trim();
    if cfg!(windows) && said.len() == 2 && said.ends_with(':') {
        return PathBuf::from(format!("{said}\\"));
    }
    PathBuf::from(said)
}

/// The folders a folder holds, by name (those hidden left out), with how many files are beside them:
/// `{ path, name, parent, folderList: [{ name, path }], fileCount }`
pub fn list(said: &str) -> Result<Value> {
    if said.trim().is_empty() {
        return Err(invalid("a folder is named by its path"));
    }
    let path = path_of(said);
    let entry_list = std::fs::read_dir(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => not_found(format!("{} is not there", path.display())),
        _ => external(format!("{} could not be read: {error}", path.display())),
    })?;
    let mut folder_list = Vec::new();
    let mut file_count = 0u64;
    for entry in entry_list.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let child = entry.path();
        let is_dir = entry.file_type().map(|kind| kind.is_dir() || (kind.is_symlink() && child.is_dir())).unwrap_or(false);
        if !is_dir {
            file_count += 1;
            continue;
        }
        if is_hidden(&child, &name) {
            continue;
        }
        folder_list.push((name.to_lowercase(), json!({ "name": name, "path": child.to_string_lossy() })));
    }
    folder_list.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(json!({
        "path": path.to_string_lossy(),
        "name": path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string_lossy().to_string()),
        "parent": path.parent().map(|parent| parent.to_string_lossy().to_string()),
        "folderList": folder_list.into_iter().map(|(_, one)| one).collect::<Vec<_>>(),
        "fileCount": file_count,
    }))
}

/// A folder made in another, under the name a person typed (where captures are sent): `{ path }`. A name
/// a file name cannot be (empty, `.`, `..`, one of `/ \ : * ? " < > |`, ending with a dot) is refused,
/// and one a folder or a file there has already, never taken over.
pub fn make(parent: &str, name: &str) -> Result<Value> {
    let name = name.trim();
    let is_bad = name.is_empty() || name == "." || name == ".." || name.ends_with('.') || name.chars().any(|character| matches!(character, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || character.is_control());
    if is_bad {
        return Err(invalid(format!("a folder cannot be named \"{name}\"")));
    }
    let parent = path_of(parent);
    if !parent.is_dir() {
        return Err(not_found(format!("{} is not there", parent.display())));
    }
    let path = parent.join(name);
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err(conflict(format!("{} is there already", path.display())));
    }
    std::fs::create_dir(&path).map_err(|error| external(format!("{} could not be made: {error}", path.display())))?;
    Ok(json!({ "path": path.to_string_lossy() }))
}

/// The places a person starts from: `[{ path, label?, group }]`, group recent (sent to lately) | folder
/// (the save folder, the usual folders of the account) | drive. Nothing is read to make it: a network
/// folder that does not answer keeps no one waiting.
pub fn place_list(recent_list: &[String], save_dir: &Path) -> Vec<Value> {
    let mut out: Vec<Value> = recent_list.iter().map(|path| json!({ "path": path, "group": "recent" })).collect();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut folder = |path: Option<PathBuf>, label: &str| {
        if let Some(path) = path.filter(|path| !seen.contains(path)) {
            out.push(json!({ "path": path.to_string_lossy(), "label": label, "group": "folder" }));
            seen.push(path);
        }
    };
    folder(Some(save_dir.to_path_buf()), "save");
    folder(dirs::desktop_dir(), "desktop");
    folder(dirs::document_dir(), "documents");
    folder(dirs::picture_dir(), "pictures");
    folder(dirs::video_dir(), "videos");
    folder(dirs::download_dir(), "downloads");
    folder(dirs::home_dir(), "home");
    for drive in drive_list() {
        out.push(json!({ "path": drive, "group": "drive" }));
    }
    out
}

/// the drives of the machine (Windows: its letters, mapped network drives too; elsewhere the root)
fn drive_list() -> Vec<String> {
    #[cfg(windows)]
    {
        let mask = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        (0..26u8).filter(|bit| mask & (1 << bit) != 0).map(|bit| format!("{}:\\", (b'A' + bit) as char)).collect()
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_string()]
    }
}

/// the folders sent to lately, `folder` put first
pub fn recent_touch(recent_list: &mut Vec<String>, folder: &str) {
    recent_list.retain(|one| one != folder);
    recent_list.insert(0, folder.to_string());
    recent_list.truncate(RECENT_COUNT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_lists_its_folders_by_name_its_hidden_ones_left_out() {
        let dir = std::env::temp_dir().join(format!("scap-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["b", "A", "c"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
        }
        std::fs::write(dir.join("one.png"), "1").unwrap();
        #[cfg(not(windows))]
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        let listed = list(&dir.to_string_lossy()).unwrap();
        let name_list: Vec<&str> = listed["folderList"].as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect();
        assert_eq!(name_list, vec!["A", "b", "c"]);
        assert_eq!(listed["fileCount"], json!(1));
        assert_eq!(listed["parent"], json!(dir.parent().unwrap().to_string_lossy()));
        assert_eq!(list(&dir.join("none").to_string_lossy()).unwrap_err().code, crate::error::CODE_NOT_FOUND);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_is_made_under_a_name_a_file_can_have_and_never_over_another() {
        let dir = std::env::temp_dir().join(format!("scap-folder-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = make(&dir.to_string_lossy(), " 2026.12 転職 ").unwrap();
        assert_eq!(made["path"], json!(dir.join("2026.12 転職").to_string_lossy()));
        assert!(dir.join("2026.12 転職").is_dir());
        assert_eq!(make(&dir.to_string_lossy(), "2026.12 転職").unwrap_err().code, crate::error::CODE_CONFLICT);
        for bad in ["", "..", "a/b", "a:b", "end."] {
            assert_eq!(make(&dir.to_string_lossy(), bad).unwrap_err().code, crate::error::CODE_INVALID, "{bad}");
        }
        assert_eq!(make(&dir.join("none").to_string_lossy(), "x").unwrap_err().code, crate::error::CODE_NOT_FOUND);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_folders_sent_to_lately_come_first_once_each() {
        let mut recent = vec!["a".to_string(), "b".to_string()];
        recent_touch(&mut recent, "b");
        assert_eq!(recent, vec!["b", "a"]);
        for number in 0..20 {
            recent_touch(&mut recent, &number.to_string());
        }
        assert_eq!(recent.len(), RECENT_COUNT);
        let place_list = place_list(&recent, Path::new("/save"));
        assert_eq!(place_list[0], json!({ "path": "19", "group": "recent" }));
        assert!(place_list.iter().any(|one| one["label"] == json!("save") && one["path"] == json!("/save")));
    }
}
