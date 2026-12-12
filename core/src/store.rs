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
        Ok(Store { page, object, config, config_read: Mutex::new(None) })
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

    /// the data of an item written: the item made the first time, rewritten after
    pub fn data_put(&self, key: &str, kind: &str, name: &str, data: &Value) -> Result<()> {
        let text = react_doc_core::yaml::yaml_stringify(data);
        match self.object.record_of(key)? {
            Some(record) => {
                self.object.item_text_write(key, &text)?;
                if record.name != name {
                    self.object.item_record_set(key, Some(name), None, None)?;
                }
            }
            None => {
                let mut input = ObjectItemCreate::text(kind, key, "yaml");
                input.name = name.to_string();
                input.path_list = vec![path_of(key)];
                self.object.item_create(&input, text.as_bytes())?;
            }
        }
        Ok(())
    }

    /// bytes kept as a new version of an item (the item made the first time, managed by the item of
    /// `manager_key`); the id of the version, which is the one shown from now on
    pub fn bytes_put(&self, key: &str, kind: &str, name: &str, manager_key: &str, bytes: &[u8], content_type: &str, ext: &str, note: &str) -> Result<String> {
        if self.object.record_of(key)?.is_some() {
            let written = self.object.item_write(key, bytes, &ItemWrite { mode: Some(SaveMode::NewVersion), note: Some(note.to_string()), ..Default::default() })?;
            return Ok(written.version.version_id);
        }
        let mut input = ObjectItemCreate::bytes(kind, key, content_type, ext);
        input.name = name.to_string();
        input.path_list = vec![path_of(key)];
        input.note = note.to_string();
        input.save_mode = Some(SaveMode::NewVersion);
        // what it is the image of: the item of its capture manages it
        if let Some(manager) = self.object.record_of(manager_key)? {
            input.manager = Some(OwnerRef::new(format!("asset:local/{}", manager.item_id)));
        }
        let place = self.object.item_create(&input, bytes)?;
        place.meta.as_ref().map(|meta| meta.version_id_head.clone()).filter(|version| !version.is_empty()).ok_or_else(|| external("the item was made without a version"))
    }

    /// the file of a version of an item ("" or "head": the one shown)
    pub fn version_file(&self, key: &str, version_id: &str) -> Option<PathBuf> {
        self.object.item_file_of(key, if version_id.is_empty() { "head" } else { version_id }).ok().filter(|file| file.is_file())
    }

    /// another version of an item made the one shown
    pub fn head_set(&self, key: &str, version_id: &str) -> Result<()> {
        self.object.version_head_set(key, version_id)?;
        Ok(())
    }

    /// an item removed for good, with every version of it; one that is not there is no failure
    pub fn purge(&self, key: &str) -> Result<()> {
        if self.object.record_of(key)?.is_some() {
            self.object.item_purge(key)?;
        }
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
