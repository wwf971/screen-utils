//! Where the app keeps its data, and its data moved (doc/scap_core.md#the-data-folder). The data of the
//! app is the folder `workspace/` of its data folder; nothing else of that folder is the app's, so a
//! person may point the app at a folder holding other things.
//!
//! ```text
//! {default}/                     the folder data beside the folder of the exe (a debug build: data-dev/)
//!   data-location.yaml           where the data is when it is not here: { path, removePending? }
//!   workspace/                   the data, when it is here
//! {chosen}/workspace/            the data, at the folder a person chose
//! ```
//!
//! A path is written as a person types it and read at every start (`path_expand`): `~` is the home
//! folder; `%NAME%`, `$NAME` and `${NAME}` are variables of the environment. `SCAP_DATA_DIR` (a test
//! instance, a second workspace) names the folder itself and cannot be changed from the app.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

use crate::error::{Result, external, invalid};

pub const LOCATION_FILE: &str = "data-location.yaml";
pub const WORKSPACE: &str = "workspace";

/// a path as typed, with `~` and the variables of the environment read: an absolute path
pub fn path_expand(said: &str) -> Result<PathBuf> {
    let said = said.trim();
    if said.is_empty() {
        return Err(invalid("no folder is said"));
    }
    let mut out = String::new();
    let chars: Vec<char> = said.chars().collect();
    let mut index = 0;
    // ~ standing first, alone or before a separator: the home folder
    if chars[0] == '~' && (chars.len() == 1 || chars[1] == '/' || chars[1] == '\\') {
        let home = dirs::home_dir().ok_or_else(|| invalid("the home folder of this account is not known"))?;
        out.push_str(&home.to_string_lossy());
        index = 1;
    }
    let variable = |name: &str| -> Result<String> {
        std::env::var(name).map_err(|_| invalid(format!("the variable {name} is not set on this machine")))
    };
    let is_name = |character: char| character.is_ascii_alphanumeric() || character == '_' || character == '(' || character == ')';
    while index < chars.len() {
        let character = chars[index];
        if character == '%' {
            if let Some(end) = chars[index + 1..].iter().position(|one| *one == '%') {
                let name: String = chars[index + 1..index + 1 + end].iter().collect();
                if !name.is_empty() && name.chars().all(is_name) {
                    out.push_str(&variable(&name)?);
                    index += end + 2;
                    continue;
                }
            }
        } else if character == '$' {
            if chars.get(index + 1) == Some(&'{') {
                if let Some(end) = chars[index + 2..].iter().position(|one| *one == '}') {
                    let name: String = chars[index + 2..index + 2 + end].iter().collect();
                    out.push_str(&variable(&name)?);
                    index += end + 3;
                    continue;
                }
            } else {
                let name: String = chars[index + 1..].iter().take_while(|one| one.is_ascii_alphanumeric() || **one == '_').collect();
                if !name.is_empty() {
                    out.push_str(&variable(&name)?);
                    index += name.chars().count() + 1;
                    continue;
                }
            }
        }
        out.push(character);
        index += 1;
    }
    let path = PathBuf::from(out);
    if !path.is_absolute() {
        return Err(invalid(format!("{} is not a whole path (from a drive or the root, or from ~)", path.display())));
    }
    Ok(path)
}

/// where the data is, as `data-location.yaml` of the default folder says: `(the folder, what was typed,
/// a problem)`; with no file, or one that cannot be read, the default folder
pub fn location_read(default_dir: &Path) -> (PathBuf, String, String) {
    let file = default_dir.join(LOCATION_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else { return (default_dir.to_path_buf(), String::new(), String::new()) };
    let said = serde_yaml::from_str::<Value>(&text).ok().and_then(|value| value.get("path").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
    if said.trim().is_empty() {
        return (default_dir.to_path_buf(), String::new(), String::new());
    }
    match path_expand(&said) {
        Ok(path) => (path, said, String::new()),
        Err(error) => {
            let problem = format!("{} says {said}, which cannot be read here ({}): the default folder is used", file.display(), error.message);
            (default_dir.to_path_buf(), said, problem)
        }
    }
}

/// the folders whose data waits to be removed (`removePending`), taken out of the file
pub fn pending_take(default_dir: &Path) -> Vec<PathBuf> {
    let file = default_dir.join(LOCATION_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else { return Vec::new() };
    let Ok(mut value) = serde_yaml::from_str::<Value>(&text) else { return Vec::new() };
    let list: Vec<PathBuf> = value.get("removePending").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect();
    if !list.is_empty() {
        if let Some(object) = value.as_object_mut() {
            object.remove("removePending");
        }
        let _ = location_text_write(&file, &value);
    }
    list
}

/// where the data is said to be from now on (`said` empty: the default folder), and the folders whose
/// data is removed at the next start, once the app is no longer reading them
pub fn location_write(default_dir: &Path, said: &str, remove_pending: &[PathBuf]) -> Result<()> {
    std::fs::create_dir_all(default_dir)?;
    let file = default_dir.join(LOCATION_FILE);
    let mut value = json!({});
    if !said.trim().is_empty() {
        value["path"] = json!(said.trim());
    }
    if !remove_pending.is_empty() {
        value["removePending"] = json!(remove_pending.iter().map(|path| path.to_string_lossy().to_string()).collect::<Vec<String>>());
    }
    if value.as_object().is_some_and(|object| object.is_empty()) {
        let _ = std::fs::remove_file(&file);
        return Ok(());
    }
    location_text_write(&file, &value)
}

fn location_text_write(file: &Path, value: &Value) -> Result<()> {
    let body = serde_yaml::to_string(value).map_err(|error| external(format!("{} could not be written: {error}", file.display())))?;
    let text = format!("# Where Screen Capture keeps its data (Settings > General > Where the app keeps its data).\n# path: a folder; ~ is the home folder, %NAME% / $NAME / ${{NAME}} variables of the environment.\n{body}");
    std::fs::write(file, text).map_err(|error| external(format!("{} could not be written: {error}", file.display())))
}

/// what a folder holds, for a person choosing it: `{ exists, isEmpty, hasData, size, fileCount }`
pub fn inspect(dir: &Path) -> Value {
    let workspace = dir.join(WORKSPACE);
    let (file_count, size) = tree_size(&workspace);
    json!({
        "exists": dir.is_dir(),
        "isEmpty": std::fs::read_dir(dir).map(|mut entries| entries.next().is_none()).unwrap_or(true),
        "hasData": workspace.join(".doc-page").is_dir(),
        "fileCount": file_count,
        "size": size,
    })
}

fn tree_size(dir: &Path) -> (u64, u64) {
    let mut out = (0, 0);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            let (count, size) = tree_size(&path);
            out = (out.0 + count, out.1 + size);
        } else if let Ok(meta) = entry.metadata() {
            out = (out.0 + 1, out.1 + meta.len());
        }
    }
    out
}

/// the data of one folder copied into another, which holds none: every file, then checked by count and
/// size; answers `(files, bytes)`. A copy that fails is taken away again
pub fn workspace_copy(from_dir: &Path, to_dir: &Path) -> Result<(u64, u64)> {
    let (from, to) = (from_dir.join(WORKSPACE), to_dir.join(WORKSPACE));
    if to.exists() {
        return Err(invalid(format!("{} holds data already", to.display())));
    }
    if to_dir.starts_with(&from) {
        return Err(invalid("the new folder is inside the data it would hold"));
    }
    let copied = tree_copy(&from, &to).and_then(|_| {
        let (said, got) = (tree_size(&from), tree_size(&to));
        if said == got { Ok(got) } else { Err(external(format!("the copy holds {} files of {} bytes, the data {} of {}", got.0, got.1, said.0, said.1))) }
    });
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&to);
    }
    copied
}

fn tree_copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(|error| external(format!("{} could not be made: {error}", to.display())))?;
    for entry in std::fs::read_dir(from).map_err(|error| external(format!("{} could not be read: {error}", from.display())))? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            tree_copy(&source, &target)?;
        } else {
            std::fs::copy(&source, &target).map_err(|error| external(format!("{} could not be copied: {error}", source.display())))?;
        }
    }
    Ok(())
}

/// the data of a folder removed: its `workspace/` alone, then the folder when nothing else is left in it
/// (and it is not the default folder, which keeps the location file)
pub fn workspace_remove(dir: &Path, default_dir: &Path) -> Result<()> {
    let workspace = dir.join(WORKSPACE);
    if workspace.exists() {
        std::fs::remove_dir_all(&workspace).map_err(|error| external(format!("{} could not be removed: {error}", workspace.display())))?;
    }
    if dir != default_dir && std::fs::read_dir(dir).map(|mut entries| entries.next().is_none()).unwrap_or(false) {
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_read_with_its_home_and_variables() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(path_expand("~").unwrap(), home);
        assert_eq!(path_expand("~/Screen Capture").unwrap(), home.join("Screen Capture"));
        // a variable of the environment written three ways
        let value = std::env::var("PATH").unwrap();
        if value.starts_with('/') {
            assert_eq!(path_expand("%PATH%").unwrap(), PathBuf::from(&value));
            assert_eq!(path_expand("${PATH}").unwrap(), PathBuf::from(&value));
            assert_eq!(path_expand("$PATH").unwrap(), PathBuf::from(&value));
        }
        let home_var = if cfg!(windows) { "%USERPROFILE%" } else { "$HOME" };
        assert_eq!(path_expand(&format!("{home_var}/data")).unwrap(), home.join("data"));
        // what is no whole path, or names a variable that is not set, is refused
        assert!(path_expand("data").is_err());
        assert!(path_expand("%SCAP_NO_SUCH_VARIABLE%/data").is_err());
        assert!(path_expand("").is_err());
        // a percent that names nothing stands as it is
        assert_eq!(path_expand("/tmp/100% sure").unwrap(), PathBuf::from("/tmp/100% sure"));
    }

    #[test]
    fn the_data_is_copied_checked_and_removed_alone() {
        let root = std::env::temp_dir().join(format!("scap-data-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (old, new, default) = (root.join("old"), root.join("new"), root.join("default"));
        std::fs::create_dir_all(old.join(WORKSPACE).join(".doc-page").join("deep")).unwrap();
        std::fs::write(old.join(WORKSPACE).join(".doc-page").join("deep").join("a.yaml"), "a: 1\n").unwrap();
        std::fs::write(old.join("mine.txt"), "not the app's").unwrap();
        assert_eq!(inspect(&old)["hasData"], json!(true));
        assert_eq!(inspect(&new)["exists"], json!(false));
        assert_eq!(workspace_copy(&old, &new).unwrap(), (1, 5));
        assert!(workspace_copy(&old, &new).is_err(), "a folder holding data already is not copied over");
        // removed: the data alone; a file of the person stays, and so the folder
        workspace_remove(&old, &default).unwrap();
        assert!(!old.join(WORKSPACE).exists() && old.join("mine.txt").exists());
        // the location written, read, and the folders pending removal taken once
        location_write(&default, "~/elsewhere", &[old.clone()]).unwrap();
        let (path, said, problem) = location_read(&default);
        assert_eq!((path, said.as_str(), problem.as_str()), (dirs::home_dir().unwrap().join("elsewhere"), "~/elsewhere", ""));
        assert_eq!(pending_take(&default), vec![old.clone()]);
        assert!(pending_take(&default).is_empty());
        assert_eq!(location_read(&default).1, "~/elsewhere");
        location_write(&default, "", &[]).unwrap();
        assert!(!default.join(LOCATION_FILE).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
