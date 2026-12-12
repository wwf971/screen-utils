//! The captures a person has open, and those closed that can still be reopened (doc/scap_core.md#the-session):
//! what the tabs of the editor show. Kept as items of the frontend object **Captures** of the
//! workspace (store.rs), so the tabs are there again when the app is opened again:
//!
//! ```text
//! session                 { number, tabList: [id], activeId, closedList: [{ id, time, index }], rectLast }
//! capture.{id}            a capture: its name, when and how it was taken, its size, the version of its
//!                         image shown, what is drawn over it, where it was saved
//! capture.{id}.image      its image (PNG), a version per change: cut, scaled, drawn into
//! ```
//!
//! A tab closed is not removed: its id moves to `closedList`, the newest first, and `tab/restore`
//! puts the newest back where it stood. Only what falls off the end of that list (`tab.closedKeepCount`)
//! is removed for good, with its items.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

use crate::capture::Rect;
use crate::error::{Result, not_found};
use crate::store::Store;

pub const KIND_SESSION: &str = "session";
pub const KIND_CAPTURE: &str = "capture";
pub const KIND_IMAGE: &str = "capture-image";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub path: String,
    pub time: String,
    /// what was saved: the stamp of the capture then
    pub stamp: String,
}

/// the file of a capture a person deleted (`capture/file/delete`): the capture stays, its image kept,
/// and is no longer saved; Save writes the file again where it was
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Deleted {
    pub path: String,
    pub time: String,
    /// what the capture looked like when its file was deleted: changed after, it holds what no file holds
    pub stamp: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Capture {
    pub id: String,
    /// image | record
    pub kind: String,
    /// the name it is saved under, without extension: made when it was taken
    pub name: String,
    pub number: u64,
    /// when it was taken, with its zone
    pub time: String,
    /// region | screen | window | file | paste | record
    pub mode: String,
    pub width: u32,
    pub height: u32,
    /// where it came from: `{ rect }` of the desktop, or `{ path }` of a file opened
    pub source: Value,
    /// the version of its image that is shown
    pub image_version: String,
    /// what is drawn over the image, in the order drawn (the page's shapes, kept as they are)
    pub annotation_list: Vec<Value>,
    pub saved: Option<Saved>,
    /// its file deleted by a person (absent: never); a save after it takes it away
    pub deleted: Option<Deleted>,
    /// of a recording: `{ path, format, timeMs, frameCount, size, rect, fps }`
    pub record: Option<Value>,
}

/// a short number of a text, the same on every machine (FNV-1a)
fn text_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

impl Capture {
    pub fn key(&self) -> String {
        capture_key(&self.id)
    }

    pub fn image_key(&self) -> String {
        format!("{}.image", capture_key(&self.id))
    }

    /// what it looks like now, as one text: the version of its image and what is drawn over it
    pub fn stamp(&self) -> String {
        if self.annotation_list.is_empty() { self.image_version.clone() } else { format!("{}:{}", self.image_version, text_hash(&Value::Array(self.annotation_list.clone()).to_string())) }
    }

    /// whether it holds something no file holds. A capture whose file a person deleted holds what they
    /// chose to have no file of: only a change after it is something no file holds
    pub fn is_dirty(&self) -> bool {
        if self.kind == "record" {
            return false;
        }
        match (&self.saved, &self.deleted) {
            (Some(saved), _) => saved.stamp != self.stamp(),
            (None, Some(deleted)) => deleted.stamp != self.stamp(),
            (None, None) => true,
        }
    }

    /// whether the file it was saved to is there now
    pub fn is_file_found(&self) -> bool {
        self.saved.as_ref().is_some_and(|saved| std::path::Path::new(&saved.path).is_file())
    }

    pub fn view(&self) -> Value {
        let mut view = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        view["isDirty"] = json!(self.is_dirty());
        view["isFileFound"] = json!(self.is_file_found());
        view
    }
}

pub fn capture_key(id: &str) -> String {
    format!("capture.{id}")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Closed {
    pub id: String,
    pub time: String,
    /// where its tab stood
    pub index: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionData {
    /// how many captures were taken: the number of the next one is this + 1
    pub number: u64,
    pub tab_list: Vec<String>,
    pub active_id: String,
    /// the newest first
    pub closed_list: Vec<Closed>,
    /// the rectangle captured last (`capture/repeat`)
    pub rect_last: Option<Value>,
}

pub struct Session {
    pub data: SessionData,
    capture_by_id: HashMap<String, Capture>,
}

impl Session {
    /// the session as the store keeps it; a tab whose capture is gone is dropped
    pub fn read(store: &Store) -> Session {
        let mut data: SessionData = store.data_get(KIND_SESSION).and_then(|value| serde_json::from_value(value).ok()).unwrap_or_default();
        let mut capture_by_id = HashMap::new();
        for id in data.tab_list.iter().chain(data.closed_list.iter().map(|closed| &closed.id)) {
            if let Some(capture) = store.data_get(&capture_key(id)).and_then(|value| serde_json::from_value::<Capture>(value).ok()).filter(|capture| capture.id == *id) {
                capture_by_id.insert(id.clone(), capture);
            }
        }
        data.tab_list.retain(|id| capture_by_id.contains_key(id));
        data.closed_list.retain(|closed| capture_by_id.contains_key(&closed.id));
        if !data.tab_list.contains(&data.active_id) {
            data.active_id = data.tab_list.last().cloned().unwrap_or_default();
        }
        Session { data, capture_by_id }
    }

    pub fn write(&self, store: &Store) -> Result<()> {
        store.data_put(KIND_SESSION, KIND_SESSION, "Session", &serde_json::to_value(&self.data).unwrap_or_else(|_| json!({})))
    }

    pub fn capture(&self, id: &str) -> Result<&Capture> {
        self.capture_by_id.get(id).ok_or_else(|| not_found(format!("there is no capture {id}")))
    }

    pub fn capture_write(&mut self, store: &Store, capture: Capture) -> Result<()> {
        store.data_put(&capture.key(), KIND_CAPTURE, &capture.name, &serde_json::to_value(&capture).unwrap_or_else(|_| json!({})))?;
        self.capture_by_id.insert(capture.id.clone(), capture);
        Ok(())
    }

    /// a capture added as the tab after the one shown, and shown
    pub fn tab_add(&mut self, store: &Store, capture: Capture) -> Result<()> {
        let id = capture.id.clone();
        self.capture_write(store, capture)?;
        let at = self.data.tab_list.iter().position(|one| *one == self.data.active_id).map(|index| index + 1).unwrap_or(self.data.tab_list.len());
        self.data.tab_list.insert(at, id.clone());
        self.data.active_id = id;
        self.write(store)
    }

    /// tabs closed: kept among the closed, the one closed last first; what falls off the end is removed for good
    pub fn tab_close(&mut self, store: &Store, id_list: &[String], time: &str, keep_count: usize) -> Result<()> {
        for id in id_list {
            let Some(index) = self.data.tab_list.iter().position(|one| one == id) else { continue };
            self.data.tab_list.remove(index);
            self.data.closed_list.insert(0, Closed { id: id.clone(), time: time.to_string(), index });
            if self.data.active_id == *id {
                self.data.active_id = self.data.tab_list.get(index).or_else(|| self.data.tab_list.get(index.wrapping_sub(1))).cloned().unwrap_or_default();
            }
        }
        self.closed_trim(store, keep_count)?;
        self.write(store)
    }

    /// the tab closed last (or the one named) put back where it stood, and shown
    pub fn tab_restore(&mut self, store: &Store, id: Option<&str>) -> Result<String> {
        let position = match id {
            Some(id) => self.data.closed_list.iter().position(|closed| closed.id == id),
            None => (!self.data.closed_list.is_empty()).then_some(0),
        };
        let Some(position) = position else { return Err(not_found("no closed tab is left to reopen")) };
        let closed = self.data.closed_list.remove(position);
        let at = closed.index.min(self.data.tab_list.len());
        self.data.tab_list.insert(at, closed.id.clone());
        self.data.active_id = closed.id.clone();
        self.write(store)?;
        Ok(closed.id)
    }

    /// the closed tabs beyond `keep_count` removed for good
    pub fn closed_trim(&mut self, store: &Store, keep_count: usize) -> Result<()> {
        while self.data.closed_list.len() > keep_count {
            let Some(closed) = self.data.closed_list.pop() else { break };
            if let Some(capture) = self.capture_by_id.remove(&closed.id) {
                store.purge(&capture.image_key())?;
                store.purge(&capture.key())?;
            }
        }
        Ok(())
    }

    pub fn view(&self) -> Value {
        let tab_list: Vec<Value> = self.data.tab_list.iter().filter_map(|id| self.capture_by_id.get(id)).map(Capture::view).collect();
        let closed_list: Vec<Value> = self
            .data
            .closed_list
            .iter()
            .filter_map(|closed| self.capture_by_id.get(&closed.id).map(|capture| json!({ "id": closed.id, "time": closed.time, "name": capture.name, "kind": capture.kind, "width": capture.width, "height": capture.height })))
            .collect();
        json!({ "tabList": tab_list, "activeId": self.data.active_id, "closedList": closed_list, "number": self.data.number, "rectLast": self.data.rect_last })
    }

    pub fn rect_last(&self) -> Option<Rect> {
        self.data.rect_last.as_ref().and_then(|said| Rect::of(said).ok())
    }
}
