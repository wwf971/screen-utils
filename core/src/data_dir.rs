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
//!
//! What is done is rust-common's `common-data-folder`; the app adds the note at the top of the location
//! file, which says whose data it is.

use std::path::{Path, PathBuf};

use crate::error::Result;

pub use common_data_folder::{LOCATION_FILE, WORKSPACE, inspect, location_read, pending_take};

/// what the location file says first, to a person reading it
const LOCATION_NOTE: &str = "# Where Screen Capture keeps its data (Settings > General > Where the app keeps its data).";

/// a path as typed, with `~` and the variables of the environment read: an absolute path
pub fn path_expand(said: &str) -> Result<PathBuf> {
    Ok(common_data_folder::path_expand(said)?)
}

/// where the data is said to be from now on (`said` empty: the default folder), and the folders whose
/// data is removed at the next start, once the app is no longer reading them
pub fn location_write(default_dir: &Path, said: &str, remove_pending: &[PathBuf]) -> Result<()> {
    Ok(common_data_folder::location_write(default_dir, said, remove_pending, LOCATION_NOTE)?)
}

/// the data of one folder copied into another, which holds none, then checked: `(files, bytes)`
pub fn workspace_copy(from_dir: &Path, to_dir: &Path) -> Result<(u64, u64)> {
    Ok(common_data_folder::workspace_copy(from_dir, to_dir)?)
}

/// the data of a folder removed: its `workspace/` alone, then the folder when nothing else is in it
pub fn workspace_remove(dir: &Path, default_dir: &Path) -> Result<()> {
    Ok(common_data_folder::workspace_remove(dir, default_dir)?)
}
