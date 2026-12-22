//! Where the app keeps what it holds (doc/scap_core.md#where-it-is-kept): frontend objects of a
//! react-doc doc page, the workspace of its data folder, written in the files of react-doc's asset
//! layer by react-doc's Rust core (react-doc-core), with no react-doc process:
//!
//! ```text
//! {data}/workspace/                              a doc page: served by react-doc, it shows these objects
//!   .doc-page/object-frontend/{id}--Captures/    type screen-capture.session (react-doc-package/screen-capture/type.yaml)
//!     item/local/session/…                         the session of the tabs
//!     item/local/capture/…                         a capture each
//!     item/local/image/…                           the image of each, a version per change
//!   .doc-page/object-frontend/{id}--Config/      type app-config.config: the settings, as config layers
//!   .doc-page/hotkey/main.yaml                   the keys a person changed (hotkey.rs)
//! ```
//!
//! This module is the one place that knows react-doc-core: the rest of the core asks it for an item
//! by its key.

use react_doc_core::asset::{OwnerRef, SaveMode};
use react_doc_core::{AppConfig, CoreError, DocPage, DocPageInit, ItemWrite, ObjectCreate, ObjectFrontend, ObjectItemCreate};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config;
use crate::error::{Error, Result, conflict, external, invalid, not_found};

const TYPE_TEXT: &str = include_str!("../../react-doc-package/screen-capture/type.yaml");
pub const TYPE_SESSION: &str = "screen-capture.session";

impl From<CoreError> for Error {
    fn from(error: CoreError) -> Self {
        match error.code {
            react_doc_core::answer::CODE_INVALID => invalid(error.message),
            react_doc_core::answer::CODE_NOT_FOUND => not_found(error.message),
            react_doc_core::answer::CODE_CHANGED => conflict(error.message),
            _ => external(error.message),
        }
    }
}

pub struct Store {
    page: DocPage,
    object: ObjectFrontend,
    config: AppConfig,
    /// the config as it was read a moment ago: asked many times while one thing is done
    config_read: Mutex<Option<(Instant, Value)>>,
    /// the items the store read or wrote, by their keys: what is asked of an item at every write (is it
    /// there, under which name, where its files lie) is answered from here, never by reading the lists of
    /// the object again. What it remembers is tried, and asked of the object again when it no longer
    /// holds (an item removed outside the app)
    known: Mutex<HashMap<String, Known>>,
    /// every item of the object was read into `known` (the session read at the start): a key it does
    /// not hold is the key of no item, and nothing is read to learn so
    is_known_whole: std::sync::atomic::AtomicBool,
}

/// what is remembered of an item
#[derive(Debug, Clone, Default)]
struct Known {
    item_id: String,
    name: String,
    /// the folder of its files and their extension, once seen
    item_dir: Option<PathBuf>,
    file_ext: String,
}

impl Known {
    fn of(place: &react_doc_core::ItemPlace) -> Known {
        Known { item_id: place.record.item_id.clone(), name: place.record.name.clone(), item_dir: place.item_dir.clone(), file_ext: place.meta.as_ref().map(|meta| meta.file_ext.clone()).unwrap_or_default() }
    }
}

/// the path of an item by its key: /capture/{id}, /image/{id}, /session
fn path_of(key: &str) -> String {
    match key.strip_prefix("capture.") {
        Some(rest) => match rest.strip_suffix(".image") {
            Some(id) => format!("/image/{id}"),
            None => format!("/capture/{rest}"),
        },
        None => format!("/{key}"),
    }
}

impl Store {
    /// the workspace of a data folder: its doc page and its objects made by the first thing kept
    pub fn open(data_dir: &Path) -> Result<Store> {
        let mut page = DocPage::ensure(
            data_dir.join("workspace"),
            &DocPageInit { alias: "screen-capture".into(), title: "Screen Capture".into(), package_list: vec!["app-config".into(), "screen-capture".into()], ..Default::default() },
        )?;
        page.type_text_add("screen-capture/type.yaml", TYPE_TEXT);
        let object = page.object_ensure(&ObjectCreate {
            type_id: TYPE_SESSION.into(),
            name: "Captures".into(),
            description: "The captures open in Screen Capture and those closed that can still be reopened, each with its image.".into(),
            ..Default::default()
        })?;
        let config = AppConfig::new(&page, "Config", config::APP, config::declare_list());
        Ok(Store { page, object, config, config_read: Mutex::new(None), known: Mutex::new(HashMap::new()), is_known_whole: std::sync::atomic::AtomicBool::new(false) })
    }

    fn known(&self) -> std::sync::MutexGuard<'_, HashMap<String, Known>> {
        self.known.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// what is known of an item: as remembered, else as the object records it now (None: it has none of that key)
    fn known_of(&self, key: &str) -> Result<Option<Known>> {
        if let Some(known) = self.known().get(key) {
            return Ok(Some(known.clone()));
        }
        if self.is_known_whole.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(record) = self.object.record_of(key)? else { return Ok(None) };
        let known = Known { item_id: record.item_id, name: record.name, ..Known::default() };
        self.known().insert(key.to_string(), known.clone());
        Ok(Some(known))
    }

    /// what was remembered of an item no longer holds: whether the object still records it
    fn known_again(&self, key: &str) -> Result<bool> {
        self.known().remove(key);
        self.is_known_whole.store(false, std::sync::atomic::Ordering::Relaxed);
        Ok(self.known_of(key)?.is_some())
    }

    pub fn workspace_dir(&self) -> PathBuf {
        self.page.dir.clone()
    }

    /// an id as react-doc makes them
    pub fn id_new(&self) -> String {
        react_doc_core::id::id_ms48_create()
    }

    /// the data of an item (yaml); None when there is none
    pub fn data_get(&self, key: &str) -> Option<Value> {
        self.object.item_data_read(key).ok()
    }

    /// the data of every item of a kind by its key, the items found in one pass: asked one by one (data_get),
    /// each is looked for among all of them, which takes a minute where there are hundreds
    pub fn data_by_key(&self, kind: &str) -> HashMap<String, Value> {
        let Ok(place_list) = self.object.item_list() else { return HashMap::new() };
        {
            let mut known = self.known();
            for place in &place_list {
                known.insert(place.record.key.clone(), Known::of(place));
            }
        }
        self.is_known_whole.store(true, std::sync::atomic::Ordering::Relaxed);
        place_list
            .into_iter()
            .filter(|place| place.record.kind == kind)
            .filter_map(|place| {
                let (item_dir, meta) = (place.item_dir?, place.meta?);
                let text = react_doc_core::asset::item::version_data_read(&item_dir, &meta, "head").ok()?.text?;
                Some((place.record.key, react_doc_core::yaml::yaml_parse(&text).ok()?))
            })
            .collect()
    }

    /// the data of an item written: the item made the first time, rewritten after
    pub fn data_put(&self, key: &str, kind: &str, name: &str, data: &Value) -> Result<()> {
        let text = react_doc_core::yaml::yaml_stringify(data);
        if let Some(known) = self.known_of(key)? {
            // rewritten at every step (the session at every change of the tabs): its writes leave one event
            match self.object.item_write(key, text.as_bytes(), &ItemWrite { is_event_merged: true, ..Default::default() }) {
                Ok(_) => {
                    if known.name != name {
                        self.object.item_record_set(key, Some(name), None, None)?;
                        if let Some(known) = self.known().get_mut(key) {
                            known.name = name.to_string();
                        }
                    }
                    return Ok(());
                }
                // remembered, and gone since: made again below
                Err(error) if error.code == react_doc_core::answer::CODE_NOT_FOUND && !self.known_again(key)? => {}
                Err(error) => return Err(error.into()),
            }
        }
        let mut input = ObjectItemCreate::text(kind, key, "yaml");
        input.name = name.to_string();
        input.path_list = vec![path_of(key)];
        let place = match self.object.item_create(&input, text.as_bytes()) {
            Ok(place) => place,
            // the object holds an item of that key the store did not know (made outside the app): written, not made
            Err(_) if self.known_again(key)? => return self.data_put(key, kind, name, data),
            Err(error) => return Err(error.into()),
        };
        self.known().insert(key.to_string(), Known::of(&place));
        Ok(())
    }

    /// bytes kept as a new version of an item (the item made the first time, managed by the item of
    /// `manager_key`); the id of the version, which is the one shown from now on
    pub fn bytes_put(&self, key: &str, kind: &str, name: &str, manager_key: &str, bytes: &[u8], content_type: &str, ext: &str, note: &str) -> Result<String> {
        if self.known_of(key)?.is_some() {
            match self.object.item_write(key, bytes, &ItemWrite { mode: Some(SaveMode::NewVersion), note: Some(note.to_string()), ..Default::default() }) {
                Ok(written) => return Ok(written.version.version_id),
                Err(error) if error.code == react_doc_core::answer::CODE_NOT_FOUND && !self.known_again(key)? => {}
                Err(error) => return Err(error.into()),
            }
        }
        let mut input = ObjectItemCreate::bytes(kind, key, content_type, ext);
        input.name = name.to_string();
        input.path_list = vec![path_of(key)];
        input.note = note.to_string();
        input.save_mode = Some(SaveMode::NewVersion);
        // what it is the image of: the item of its capture manages it
        if let Some(manager) = self.known_of(manager_key)? {
            input.manager = Some(OwnerRef::new(format!("asset:local/{}", manager.item_id)));
        }
        let place = match self.object.item_create(&input, bytes) {
            Ok(place) => place,
            Err(_) if self.known_again(key)? => return self.bytes_put(key, kind, name, manager_key, bytes, content_type, ext, note),
            Err(error) => return Err(error.into()),
        };
        self.known().insert(key.to_string(), Known::of(&place));
        place.meta.as_ref().map(|meta| meta.version_id_head.clone()).filter(|version| !version.is_empty()).ok_or_else(|| external("the item was made without a version"))
    }

    /// the file of a version of an item ("" or "head": the one shown)
    pub fn version_file(&self, key: &str, version_id: &str) -> Option<PathBuf> {
        let is_head = version_id.is_empty() || version_id == "head";
        // a version named by its id lies where it was written, for as long as it is there
        if !is_head {
            let remembered = self.known().get(key).and_then(|known| Some(known.item_dir.as_ref()?.join(format!("{version_id}.{}", known.file_ext))));
            if let Some(file) = remembered.filter(|file| file.is_file()) {
                return Some(file);
            }
        }
        let file = self.object.item_file_of(key, if is_head { "head" } else { version_id }).ok().filter(|file| file.is_file())?;
        if let (Some(known), Some(item_dir), Some(ext)) = (self.known().get_mut(key), file.parent(), file.extension().and_then(|ext| ext.to_str())) {
            known.item_dir = Some(item_dir.to_path_buf());
            known.file_ext = ext.to_string();
        }
        Some(file)
    }

    /// another version of an item made the one shown
    pub fn head_set(&self, key: &str, version_id: &str) -> Result<()> {
        self.object.version_head_set(key, version_id)?;
        Ok(())
    }

    /// an item removed for good, with every version of it; one that is not there is no failure
    pub fn purge(&self, key: &str) -> Result<()> {
        if self.known_of(key)?.is_some() {
            match self.object.item_purge(key) {
                Ok(()) => {}
                Err(error) if error.code == react_doc_core::answer::CODE_NOT_FOUND && !self.known_again(key)? => {}
                Err(error) => return Err(error.into()),
            }
        }
        self.known().remove(key);
        Ok(())
    }

    /// the config as it stands: `{ value: { key: value }, sourceByKey, problemList, declareList }`
    pub fn config_get(&self) -> Value {
        let mut read = self.config_read.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((at, value)) = read.as_ref() {
            if at.elapsed() < Duration::from_secs(2) {
                return value.clone();
            }
        }
        let value = match self.config.stack() {
            Ok(stack) => json!({
                "value": stack.value,
                "sourceByKey": stack.source_by_key,
                "problemList": stack.problem_list.iter().map(|problem| json!({ "layer": problem.layer, "partition": problem.partition, "key": problem.key, "kind": problem.kind, "message": problem.message })).collect::<Vec<Value>>(),
                "declareList": stack.declare_list,
            }),
            // a config that cannot be read is its defaults, and says so
            Err(error) => {
                let declare_list = config::declare_list();
                let value: serde_json::Map<String, Value> = declare_list.iter().filter_map(|declare| Some((declare["key"].as_str()?.to_string(), declare["default"].clone()))).collect();
                json!({ "value": value, "sourceByKey": {}, "problemList": [{ "message": error.message }], "declareList": declare_list })
            }
        };
        *read = Some((Instant::now(), value.clone()));
        value
    }

    /// a key of the config set in the layer of this machine (made by the first change)
    pub fn config_set(&self, key: &str, value: &Value) -> Result<()> {
        self.config.value_set(key, value)?;
        *self.config_read.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        Ok(())
    }
}
