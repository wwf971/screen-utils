//! Screen Capture's side of File Search (doc/scap_core.md#sent-to-a-folder): a folder found by its name
//! through the index File Search keeps of the person's drives, instead of being walked down to.
//!
//! File Search is another program: it is found by the discovery file it writes while it runs (in the
//! person's own folder, under `FileSearch`; FSCH_API_FILE names another, as it does for File Search
//! itself) and asked through its local api (rust-common's `common-local-service`: the loopback and its
//! token). **Depended on by name, its absence tolerated**: not running, its api turned off or not
//! answering, a folder is still gone to through the folders, and what is missing is said with what to
//! do. Where it was seen running is remembered, so it can be started from here.

use std::path::PathBuf;
use std::time::Duration;

use common_local_service::Client;
use serde_json::{Value, json};

use crate::error::{Result, conflict};

const LABEL: &str = "File Search";
const SERVICE_NAME: &str = "FileSearch";

fn discovery_file() -> PathBuf {
    match std::env::var_os("FSCH_API_FILE") {
        Some(said) => PathBuf::from(said),
        None => common_local_service::discovery_file(SERVICE_NAME),
    }
}

/// why File Search cannot be asked now: a kind the page words, and the core's own words
#[derive(Clone, Copy)]
enum Why {
    /// no discovery file: not running, or its programs' search turned off
    NotRunning,
    /// a discovery file nobody answers at: ended without removing it
    NoAnswer,
    /// a discovery file that is no such file
    Unreadable,
}

impl Why {
    fn kind(self) -> &'static str {
        match self {
            Why::NotRunning => "notRunning",
            Why::NoAnswer => "noAnswer",
            Why::Unreadable => "unreadable",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Why::NotRunning => "File Search is not running, or does not let programs search (its Settings > General > Other programs).",
            Why::NoAnswer => "File Search does not answer: it may have ended without saying so. Start it again.",
            Why::Unreadable => "File Search's discovery file could not be read.",
        }
    }
}

/// File Search running and answering, with what its discovery file says; else why not
fn connect() -> std::result::Result<(Client, Value), Why> {
    let file = discovery_file();
    let said = common_local_service::discovery_read(&file).ok_or(Why::NotRunning)?;
    let client = Client::of_file(&file, LABEL).ok_or(Why::Unreadable)?;
    match client.call_within("app/info", &json!({}), Duration::from_secs(5)) {
        Ok(_) => Ok((client, said)),
        Err(_) => Err(Why::NoAnswer),
    }
}

/// `{ isFound, why, whyKind, version?, exe? }`: whether a folder can be found by its name now (`whyKind`:
/// notRunning | noAnswer | unreadable, which the page words in its language); `exe`: where File Search
/// runs from, seen in its discovery file (to start it again later)
pub fn state() -> Value {
    match connect() {
        Ok((_, said)) => json!({ "isFound": true, "why": "", "whyKind": "", "version": said["version"], "exe": said["exe"] }),
        Err(why) => json!({ "isFound": false, "why": why.text(), "whyKind": why.kind() }),
    }
}

/// The folders whose names hold the words (File Search's words: a space is AND, `"a phrase"`, `*`, a
/// word holding `/` or `\` read in the whole path): `{ total, ms, rowList: [{ path, name, folder }] }`
pub fn folder_search(text: &str, limit: u64) -> Result<Value> {
    let (client, _) = connect().map_err(|why| conflict(why.text()))?;
    let found = client.call("search/simple", &json!({ "text": text, "kind": "folder", "limit": limit.clamp(1, 1000) }))?;
    let row_list: Vec<Value> = found["rowList"].as_array().into_iter().flatten().map(|row| json!({ "path": row["path"], "name": row["name"], "folder": row["folder"] })).collect();
    Ok(json!({ "total": found["total"], "ms": found["ms"], "rowList": row_list }))
}

/// File Search started (minimized: it keeps its index) from where it was seen running, and waited for
pub fn start(exe: &str) -> Result<Value> {
    if exe.is_empty() {
        return Err(conflict("Screen Capture has not seen File Search running yet: start it once yourself."));
    }
    common_local_service::start_wait(&PathBuf::from(exe), &["--minimized"], &discovery_file(), LABEL, Duration::from_secs(40), |client| {
        client.call_within("app/info", &json!({}), Duration::from_secs(5)).is_ok()
    })?;
    Ok(state())
}
