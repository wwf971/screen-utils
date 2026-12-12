//! The apis of the core (doc/scap_impl.md#the-apis): every capability by a name, taking one value
//! (some of them bytes beside it) and answering `{ code, message, data }`. The window calls them
//! through one command of its own, the command line through `scap call` and `scap serve`: a
//! transport adds no logic.
//!
//! ```text
//! app/info      screen/list      zone/list
//! config/get    config/set { key, value }           name/explain { format?, zone? }
//! config/export/plan             config/export { path? }   (a file of the settings: settings_file.rs)
//! config/import/read { path }    config/import { path, mode: replace | merge }
//! hotkey/get    hotkey/set { bindingList }
//! session/get
//! capture/take { mode: region | screen | window | repeat, rect?, screenId? }
//! capture/open { path }          capture/add { mode, name? } + bytes (an image pasted or dropped)
//! frozen/take                    frozen/crop { token, screenId, rect }      frozen/drop { token }
//! capture/crop { id, rect, annotationList? }        capture/resize { id, width, height, annotationList? }
//! capture/image/set { id, annotationList? } + bytes   (what is drawn made part of the image)
//! capture/state/set { id, imageVersion?, annotationList? }     (undo, redo, a shape drawn)
//! capture/save/plan { id, format? }                 capture/save { id, path?, format? } (+ bytes)
//! capture/name/set { id, name }                    capture/file/delete { id }   (its saved file; the capture stays)
//! tab/activate { id }   tab/move { id, index }   tab/close { id | idList }   tab/closeOthers { id }
//! tab/closeAll          tab/restore { id? }      closed/clear
//! record/start { rect, format?, fps? }   record/pause { isPaused }   record/state   record/stop
//! ```
//!
//! What changes the tabs answers `{ id?, session }`: the session as it is after it. A file of the
//! core is read by its place (`file_get`): `capture/{id}/{version}`, `frozen/{token}/{screenId}.bmp`,
//! `record/{id}`.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::capture::{self, Frame, Rect, Screen};
use crate::command::{command_list_view, command_of};
use crate::config::{flag_of, number_of, text_of};
use crate::error::{CODE_OK, Error, Result, conflict, external, invalid, not_found, refused};
use crate::hotkey::{self, Binding, KeyMap};
use crate::image_ops;
use crate::name_format::{self, NameVars, Zone};
use crate::record::{self, RecordFormat, RecordOption, Recorder};
use crate::session::{Capture, Deleted, KIND_IMAGE, Saved, Session};
use crate::settings_file::{self, SettingsFile};
use crate::store::Store;

pub const APP_NAME: &str = "Screen Capture";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const HOTKEY_DEFAULT: &str = include_str!("../hotkey/default.yaml");

struct Frozen {
    token: String,
    time: DateTime<Utc>,
    list: Vec<(Screen, Arc<Frame>)>,
}

struct Recording {
    recorder: Recorder,
    name: String,
    number: u64,
    time: DateTime<Utc>,
}

struct Inner {
    store: Store,
    session: Session,
    frozen: Option<Frozen>,
    recording: Option<Recording>,
}

pub struct Api {
    inner: Mutex<Inner>,
    data_dir: PathBuf,
}

/// a file of the core, as `file_get` answers it
pub enum FileGot {
    /// its content type and its bytes
    Bytes(String, Arc<Vec<u8>>),
    /// its content type and where it is: read by whoever serves it, in pieces when it is large
    Path(String, PathBuf),
}

fn param_text<'a>(param: &'a Value, key: &str) -> &'a str {
    param.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

fn param_need<'a>(param: &'a Value, key: &str) -> Result<&'a str> {
    Some(param_text(param, key)).filter(|said| !said.is_empty()).ok_or_else(|| invalid(format!("{key} is not said")))
}

/// `%41` and `+` of an address read back
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = (bytes[index] == b'%' && index + 3 <= bytes.len()).then(|| std::str::from_utf8(&bytes[index + 1..index + 3]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok())).flatten();
        match (bytes[index], hex) {
            (_, Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                index += 1;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn content_type_of(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn ext_of(path: &str) -> String {
    Path::new(path).extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// A value of a key of the config checked as it will be read, beyond its declared type: a value typed
/// in the settings and a value of a file of the settings alike
fn config_check(key: &str, value: &Value) -> Result<()> {
    let declare_list = crate::config::declare_list();
    let declare = declare_list.iter().find(|one| one["key"] == json!(key)).ok_or_else(|| not_found(format!("no setting {key}")))?;
    match react_doc_core::app_config::data::value_check(declare, value) {
        "" => {}
        "range" => return Err(invalid(format!("{value} is outside what {key} takes ({} to {})", declare["min"], declare["max"]))),
        "enum" => return Err(invalid(format!("{value} is not one of the values of {key}"))),
        _ => return Err(invalid(format!("{value} is not a value of {key}"))),
    }
    match key {
        "save.nameFormat" => drop(name_format::format_parse(value.as_str().unwrap_or(""))?),
        "save.zone" => drop(Zone::parse(value.as_str().unwrap_or(""))?),
        "record.format" if value.as_str().is_some_and(|format| RecordFormat::of(format).is_ok_and(|format| !format.is_available())) => {
            return Err(invalid("this machine cannot write an mp4: a recording is a gif here"));
        }
        _ => {}
    }
    Ok(())
}

fn settings_file_read(path: &str) -> Result<SettingsFile> {
    let text = std::fs::read_to_string(path).map_err(|error| not_found(format!("{path} could not be read: {error}")))?;
    settings_file::document_read(&text)
}

/// a binding the app takes: its command is one, and a key of the whole system runs a command that
/// may be one, in one stroke
fn binding_check(binding: &Binding) -> Result<()> {
    let Some(api) = &binding.api else { return Ok(()) };
    let Some(command) = command_of(api) else { return Err(invalid(format!("\"{}\": {api} is no command of the app", binding.key_text))) };
    if binding.when == hotkey::WHEN_GLOBAL {
        if !command.is_global_allowed {
            return Err(invalid(format!("\"{}\": {} acts on what the editor shows, and cannot be a key of the whole system", binding.key_text, command.title)));
        }
        if binding.stroke_list.len() != 1 {
            return Err(invalid(format!("\"{}\": a key of the whole system is one stroke", binding.key_text)));
        }
    }
    Ok(())
}

/// what a binding runs, said for a person: its command's title, or that it unbinds the key
fn binding_word(api: Option<&str>) -> Value {
    match api {
        None => json!(""),
        Some(api) => json!(command_of(api).map(|command| command.title).unwrap_or(api)),
    }
}

/// png | jpg, by what is said: `jpeg` is `jpg`
fn image_format_of(text: &str) -> Result<&'static str> {
    match text.to_lowercase().as_str() {
        "png" => Ok("png"),
        "jpg" | "jpeg" => Ok("jpg"),
        other => Err(invalid(format!("an image is saved as png or jpg, not \"{other}\""))),
    }
}

impl Inner {
    fn config(&self) -> Value {
        self.store.config_get()
    }

    fn value_by_key(&self) -> Value {
        self.config()["value"].clone()
    }

    fn zone(&self, value_by_key: &Value) -> Zone {
        Zone::parse(&text_of(value_by_key, "save.zone")).unwrap_or(Zone::Local)
    }

    /// the name of a capture taken at a time: by the format a person set, by the default one where
    /// theirs cannot be read
    fn name_make(&self, value_by_key: &Value, time: DateTime<Utc>, vars: &NameVars) -> String {
        let zone = self.zone(value_by_key);
        name_format::name_of(&text_of(value_by_key, "save.nameFormat"), &zone, time, vars)
            .or_else(|_| name_format::name_of(name_format::FORMAT_DEFAULT, &zone, time, vars))
            .unwrap_or_else(|_| "capture".to_string())
    }

    fn save_dir(&self, value_by_key: &Value) -> PathBuf {
        let said = text_of(value_by_key, "save.dir");
        if !said.trim().is_empty() {
            return PathBuf::from(said.trim());
        }
        // the Downloads folder of the account, where a person looks for what a program gave them
        dirs::download_dir().or_else(|| dirs::home_dir().map(|home| home.join("Downloads"))).unwrap_or_else(|| PathBuf::from("."))
    }

    fn answer(&self, id: &str) -> Value {
        json!({ "id": id, "session": self.session.view() })
    }

    /// pixels made a capture and a tab
    fn capture_new(&mut self, frame: &Frame, mode: &str, source: Value, time: DateTime<Utc>, png: Option<&[u8]>) -> Result<Capture> {
        let value_by_key = self.value_by_key();
        let number = self.session.data.number + 1;
        let name = self.name_make(&value_by_key, time, &NameVars { number, width: frame.width, height: frame.height, mode: mode.to_string() });
        let id = self.store.id_new();
        let mut capture = Capture {
            id,
            kind: "image".into(),
            name,
            number,
            time: name_format::time_text(&self.zone(&value_by_key).at(time)),
            mode: mode.to_string(),
            width: frame.width,
            height: frame.height,
            source,
            ..Capture::default()
        };
        // the capture first: its item manages the item of its image
        self.session.capture_write(&self.store, capture.clone())?;
        let encoded;
        let bytes = match png {
            Some(bytes) => bytes,
            None => {
                encoded = image_ops::png_encode(frame, true)?;
                &encoded
            }
        };
        capture.image_version = self.store.bytes_put(&capture.image_key(), KIND_IMAGE, &capture.name, &capture.key(), bytes, "image/png", "png", "taken")?;
        self.session.data.number = number;
        self.session.tab_add(&self.store, capture.clone())?;
        Ok(capture)
    }

    fn image_read(&self, capture: &Capture) -> Result<Frame> {
        let file = self.store.version_file(&capture.image_key(), &capture.image_version).ok_or_else(|| not_found(format!("the image of {} is gone", capture.name)))?;
        image_ops::decode(&std::fs::read(file)?)
    }

    /// a new image of a capture, which becomes the one shown
    fn image_put(&mut self, mut capture: Capture, frame: &Frame, note: &str, annotation_list: Option<&Value>) -> Result<Capture> {
        capture.image_version = self.store.bytes_put(&capture.image_key(), KIND_IMAGE, &capture.name, &capture.key(), &image_ops::png_encode(frame, true)?, "image/png", "png", note)?;
        capture.width = frame.width;
        capture.height = frame.height;
        if let Some(list) = annotation_list.and_then(Value::as_array) {
            capture.annotation_list = list.clone();
        }
        self.session.capture_write(&self.store, capture.clone())?;
        Ok(capture)
    }

    fn image_capture(&self, param: &Value) -> Result<Capture> {
        let capture = self.session.capture(param_need(param, "id")?)?.clone();
        if capture.kind != "image" {
            return Err(invalid("a recording has no image to change"));
        }
        Ok(capture)
    }

    /// where a capture would be saved now: `{ dir, name, ext, path }`, a path nothing lies at
    fn save_plan(&self, capture: &Capture, format: &str) -> Result<Value> {
        let value_by_key = self.value_by_key();
        let ext = image_format_of(if format.is_empty() { value_by_key["save.format"].as_str().unwrap_or("png") } else { format })?;
        // a capture saved before goes on being saved where it is (its file deleted: where it was), unless
        // another format is asked
        let saved_path = capture.saved.as_ref().map(|saved| saved.path.clone()).or_else(|| capture.deleted.as_ref().map(|deleted| deleted.path.clone()));
        if let Some(saved_path) = saved_path.filter(|saved_path| format.is_empty() || image_format_of(&ext_of(saved_path)).ok() == Some(ext)) {
            let path = PathBuf::from(&saved_path);
            return Ok(json!({ "dir": path.parent().map(|dir| dir.to_string_lossy().to_string()).unwrap_or_default(), "name": capture.name, "ext": ext_of(&saved_path), "path": saved_path, "isSavedPath": true }));
        }
        let dir = self.save_dir(&value_by_key);
        let mut path = dir.join(format!("{}.{ext}", capture.name));
        let mut count = 1;
        while path.exists() {
            count += 1;
            path = dir.join(format!("{}_{count}.{ext}", capture.name));
        }
        Ok(json!({ "dir": dir.to_string_lossy(), "name": capture.name, "ext": ext, "path": path.to_string_lossy(), "isSavedPath": false }))
    }
}

impl Api {
    /// the core over a data folder: its workspace is made by the first thing kept
    pub fn open(data_dir: &Path) -> Result<Api> {
        std::fs::create_dir_all(data_dir)?;
        let store = Store::open(data_dir)?;
        let mut session = Session::read(&store);
        let keep_count = number_of(&store.config_get()["value"], "tab.closedKeepCount") as usize;
        if session.data.closed_list.len() > keep_count {
            session.closed_trim(&store, keep_count)?;
            session.write(&store)?;
        }
        Ok(Api { inner: Mutex::new(Inner { store, session, frozen: None, recording: None }), data_dir: data_dir.to_path_buf() })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// an api called by its name: `{ code, message, data }`
    pub fn call(&self, name: &str, param: &Value) -> Value {
        self.call_bytes(name, param, &[])
    }

    /// an api called with bytes beside its value (an image handed in)
    pub fn call_bytes(&self, name: &str, param: &Value, bytes: &[u8]) -> Value {
        match self.dispatch(name, param, bytes) {
            Ok(data) => json!({ "code": CODE_OK, "message": "", "data": data }),
            Err(Error { code, message }) => json!({ "code": code, "message": message, "data": null }),
        }
    }

    fn hotkey_file(&self) -> PathBuf {
        self.lock().store.workspace_dir().join(".doc-page").join("hotkey").join("main.yaml")
    }

    /// the maps of the keys, lowest first: the default keys of the app, then what a person changed
    pub fn hotkey_map_list(&self) -> Vec<KeyMap> {
        let is_mac = hotkey::platform_is_mac();
        vec![hotkey::map_text_read(HOTKEY_DEFAULT, "default", "the default keys of the app", is_mac), hotkey::map_file_read(&self.hotkey_file(), is_mac)]
    }

    /// the keys of the whole system the maps ask for now
    pub fn hotkey_global_list(&self) -> Vec<Binding> {
        hotkey::global_binding_list(&self.hotkey_map_list())
    }

    fn hotkey_view(&self) -> Value {
        let map_list = self.hotkey_map_list();
        json!({
            "mapList": map_list.iter().map(KeyMap::view).collect::<Vec<Value>>(),
            "commandList": command_list_view(),
            "isMac": hotkey::platform_is_mac(),
            "file": self.hotkey_file().to_string_lossy(),
        })
    }

    fn hotkey_set(&self, param: &Value) -> Result<Value> {
        let is_mac = hotkey::platform_is_mac();
        let (binding_list, problem_list) = hotkey::binding_list_read(param.get("bindingList").unwrap_or(&Value::Null), is_mac);
        if let Some(problem) = problem_list.first() {
            return Err(invalid(problem["message"].as_str().unwrap_or("a binding is wrong").to_string()));
        }
        for binding in &binding_list {
            binding_check(binding)?;
        }
        hotkey::map_file_write(&self.hotkey_file(), "the keys changed in the settings of Screen Capture", &binding_list)?;
        Ok(self.hotkey_view())
    }

    /// the bindings of the person's own keyboard map (what differs from the default keys)
    fn hotkey_own_list(&self) -> Vec<Binding> {
        hotkey::map_file_read(&self.hotkey_file(), hotkey::platform_is_mac()).binding_list
    }

    /// what a person set, written into a file of the settings (`path`: where; empty: the text alone)
    fn settings_export(&self, path: &str) -> Result<Value> {
        let config = self.lock().config();
        let setting_list: Vec<(String, Value)> = config["declareList"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|declare| declare["key"].as_str())
            // a key a layer gives: what a person set (a default is never written)
            .filter(|key| config["sourceByKey"][*key]["layer"].is_string())
            .map(|key| (key.to_string(), config["value"][key].clone()))
            .collect();
        let binding_list: Vec<Value> = self.hotkey_own_list().iter().map(Binding::view).collect();
        let time = {
            let inner = self.lock();
            name_format::time_text(&inner.zone(&inner.value_by_key()).at(Utc::now()))
        };
        let text = settings_file::document_text(&settings_file::document_make(&setting_list, &binding_list, APP_VERSION, &time))?;
        if !path.is_empty() {
            let file = Path::new(path);
            if let Some(dir) = file.parent().filter(|dir| !dir.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(file, &text).map_err(|error| external(format!("{path} could not be written: {error}")))?;
        }
        Ok(json!({ "path": path, "text": text, "settingCount": setting_list.len(), "keyCount": binding_list.len() }))
    }

    /// What importing a file would do, entry by entry: `{ kind: setting | key, id, label, key, now, file,
    /// status, message?, isReplaceOnly? }`. status: change | same | reset (back to the default: what a
    /// person set that the file does not, taken only by mode replace) | unknown (this version has no such
    /// setting or command: left out) | invalid (a value or a key this version does not take: left out).
    fn settings_import_plan(&self, path: &str, file: &SettingsFile) -> Value {
        let config = self.lock().config();
        let declare_list = crate::config::declare_list();
        let mut entry_list: Vec<Value> = Vec::new();
        for (key, value) in &file.setting_list {
            let Some(declare) = declare_list.iter().find(|one| one["key"] == json!(key)) else {
                entry_list.push(json!({ "kind": "setting", "id": format!("setting:{key}"), "label": key, "key": key, "file": value, "status": "unknown", "message": "This version has no such setting: it is left out." }));
                continue;
            };
            let now = config["value"][key.as_str()].clone();
            let (status, message) = match config_check(key, value) {
                Err(error) => ("invalid", error.message),
                Ok(()) if &now == value => ("same", String::new()),
                Ok(()) => ("change", String::new()),
            };
            entry_list.push(json!({ "kind": "setting", "id": format!("setting:{key}"), "label": declare["label"], "key": key, "now": now, "file": value, "status": status, "message": message }));
        }
        // what a person set that the file does not: back to its default when the file replaces everything
        for declare in &declare_list {
            let key = declare["key"].as_str().unwrap_or("");
            if config["sourceByKey"][key]["layer"].is_string() && !file.setting_list.iter().any(|(said, _)| said == key) && config["value"][key] != declare["default"] {
                entry_list.push(json!({ "kind": "setting", "id": format!("setting:{key}"), "label": declare["label"], "key": key, "now": config["value"][key], "file": declare["default"], "status": "reset", "isReplaceOnly": true }));
            }
        }

        let is_mac = hotkey::platform_is_mac();
        let map_list = self.hotkey_map_list();
        let topmost = |key_text: &str, map_list: &[KeyMap]| -> Option<Binding> { map_list.iter().rev().flat_map(|map| map.binding_list.iter().rev()).find(|binding| binding.key_text == key_text).cloned() };
        let own_list = self.hotkey_own_list();
        let (binding_list, problem_list) = hotkey::binding_list_read(&Value::Array(file.binding_list.clone()), is_mac);
        for problem in &problem_list {
            entry_list.push(json!({ "kind": "key", "id": format!("key:{}", problem["place"].as_str().unwrap_or("")), "label": "", "key": "", "status": "invalid", "message": problem["message"] }));
        }
        for binding in &binding_list {
            let now = topmost(&binding.key_text, &map_list);
            let mut entry = json!({
                "kind": "key", "id": format!("key:{}", binding.key_text), "label": binding_word(binding.api.as_deref()), "key": binding.key_text,
                "now": binding_word(now.as_ref().and_then(|one| one.api.as_deref())), "file": binding_word(binding.api.as_deref()),
                "isGlobal": binding.when == hotkey::WHEN_GLOBAL,
            });
            let (status, message) = match binding_check(binding) {
                Err(error) => (if binding.api.as_deref().is_some_and(|api| command_of(api).is_none()) { "unknown" } else { "invalid" }, error.message),
                Ok(()) if own_list.iter().any(|own| own.key_text == binding.key_text && own.api == binding.api && own.when == binding.when) => ("same", String::new()),
                Ok(()) => ("change", String::new()),
            };
            entry["status"] = json!(status);
            entry["message"] = json!(message);
            entry_list.push(entry);
        }
        for own in &own_list {
            if !binding_list.iter().any(|binding| binding.key_text == own.key_text) {
                let default = topmost(&own.key_text, &map_list[..1]);
                entry_list.push(json!({
                    "kind": "key", "id": format!("key:{}", own.key_text), "label": binding_word(own.api.as_deref()), "key": own.key_text,
                    "now": binding_word(own.api.as_deref()), "file": binding_word(default.as_ref().and_then(|one| one.api.as_deref())), "status": "reset", "isReplaceOnly": true,
                }));
            }
        }
        json!({ "path": path, "formatVersion": file.format_version, "app": file.app, "time": file.time, "noteList": file.note_list, "entryList": entry_list })
    }

    /// a file of the settings taken: mode replace (what it does not set goes back to its default: a
    /// restore) or merge (only what it sets). What this version does not take is left out and said.
    fn settings_import(&self, param: &Value) -> Result<Value> {
        let path = param_need(param, "path")?;
        let is_replace = match param_text(param, "mode") {
            "" | "replace" => true,
            "merge" => false,
            other => return Err(invalid(format!("an import is a replace or a merge, not \"{other}\""))),
        };
        let file = settings_file_read(path)?;
        let plan = self.settings_import_plan(path, &file);
        let entry_list = plan["entryList"].as_array().cloned().unwrap_or_default();
        let is_taken = |entry: &Value| entry["status"] == json!("change") || (is_replace && entry["status"] == json!("reset"));
        let mut setting_count = 0;
        {
            let inner = self.lock();
            for entry in entry_list.iter().filter(|entry| entry["kind"] == json!("setting") && is_taken(entry)) {
                let key = entry["key"].as_str().unwrap_or("");
                // back to the default: the key taken out of the layer
                let value = if entry["status"] == json!("reset") { Value::Null } else { entry["file"].clone() };
                inner.store.config_set(key, &value)?;
                setting_count += 1;
            }
        }
        let is_mac = hotkey::platform_is_mac();
        let (file_list, _) = hotkey::binding_list_read(&Value::Array(file.binding_list.clone()), is_mac);
        let file_list: Vec<Binding> = file_list.into_iter().filter(|binding| binding_check(binding).is_ok()).collect();
        let own_list = self.hotkey_own_list();
        let key_count = entry_list.iter().filter(|entry| entry["kind"] == json!("key") && is_taken(entry)).count();
        if key_count > 0 {
            let binding_list: Vec<Binding> = if is_replace {
                file_list
            } else {
                // a binding of the file takes the place of the person's own binding of the same key
                let mut merged: Vec<Binding> = own_list.into_iter().filter(|own| !file_list.iter().any(|binding| binding.key_text == own.key_text)).collect();
                merged.extend(file_list);
                merged
            };
            hotkey::map_file_write(&self.hotkey_file(), "the keys of a file of the settings, imported", &binding_list)?;
        }
        let left_count = entry_list.iter().filter(|entry| entry["status"] == json!("unknown") || entry["status"] == json!("invalid")).count();
        Ok(json!({ "settingCount": setting_count, "keyCount": key_count, "leftCount": left_count, "config": self.lock().config(), "hotkey": self.hotkey_view() }))
    }

    fn dispatch(&self, name: &str, param: &Value, bytes: &[u8]) -> Result<Value> {
        match name {
            "app/info" => Ok(json!({
                "name": APP_NAME, "version": APP_VERSION, "isCaptureReal": capture::is_real(), "recordFormatList": record::format_list(),
                "dataDir": self.data_dir.to_string_lossy(), "workspaceDir": self.lock().store.workspace_dir().to_string_lossy(), "platform": std::env::consts::OS,
            })),
            "screen/list" => Ok(json!({ "screenList": capture::screen_list()?.iter().map(Screen::view).collect::<Vec<Value>>(), "pointer": capture::pointer_position() })),
            "zone/list" => Ok(json!({ "zoneList": name_format::zone_name_list() })),
            "config/get" => Ok(self.lock().config()),
            "config/set" => {
                let inner = self.lock();
                let key = param_need(param, "key")?;
                let value = param.get("value").cloned().unwrap_or(Value::Null);
                if !value.is_null() {
                    config_check(key, &value)?;
                }
                inner.store.config_set(key, &value)?;
                Ok(inner.config())
            }
            "config/export/plan" => {
                let inner = self.lock();
                let value_by_key = inner.value_by_key();
                let zone = inner.zone(&value_by_key);
                let stamp = name_format::name_of("YYYYmmdd_HHMMSSZZ", &zone, Utc::now(), &NameVars { number: 0, width: 0, height: 0, mode: String::new() }).unwrap_or_default();
                Ok(json!({ "path": inner.save_dir(&value_by_key).join(format!("ScreenCapture-settings_{stamp}.yaml")).to_string_lossy() }))
            }
            "config/export" => self.settings_export(param_text(param, "path")),
            "config/import/read" => {
                let path = param_need(param, "path")?;
                let file = settings_file_read(path)?;
                Ok(self.settings_import_plan(path, &file))
            }
            "config/import" => self.settings_import(param),
            "name/explain" => {
                let inner = self.lock();
                let value_by_key = inner.value_by_key();
                let format = param.get("format").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| text_of(&value_by_key, "save.nameFormat"));
                let zone = Zone::parse(&param.get("zone").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| text_of(&value_by_key, "save.zone")))?;
                name_format::format_explain(&format, &zone, Utc::now(), &NameVars { number: inner.session.data.number + 1, width: 1920, height: 1080, mode: "region".into() })
            }
            "hotkey/get" => Ok(self.hotkey_view()),
            "hotkey/set" => self.hotkey_set(param),
            "session/get" => Ok(self.lock().session.view()),
            "capture/take" => self.capture_take(param),
            "capture/open" => {
                let path = param_need(param, "path")?;
                let read = std::fs::read(path).map_err(|error| not_found(format!("{path} could not be read: {error}")))?;
                self.capture_add(&json!({ "mode": "file", "path": path }), &read)
            }
            "capture/add" => self.capture_add(param, bytes),
            "frozen/take" => self.frozen_take(),
            "frozen/crop" => self.frozen_crop(param),
            "frozen/drop" => {
                self.lock().frozen = None;
                Ok(json!({}))
            }
            "capture/crop" => {
                let mut inner = self.lock();
                let capture = inner.image_capture(param)?;
                let frame = image_ops::crop(&inner.image_read(&capture)?, &Rect::of(&param["rect"])?)?;
                let capture = inner.image_put(capture, &frame, "cropped", param.get("annotationList"))?;
                Ok(inner.answer(&capture.id))
            }
            "capture/resize" => {
                let mut inner = self.lock();
                let capture = inner.image_capture(param)?;
                let size = |key: &str| param.get(key).and_then(Value::as_f64).map(|value| value.round() as u32).ok_or_else(|| invalid(format!("{key} is not said")));
                let frame = image_ops::resize(&inner.image_read(&capture)?, size("width")?, size("height")?)?;
                let capture = inner.image_put(capture, &frame, "resized", param.get("annotationList"))?;
                Ok(inner.answer(&capture.id))
            }
            "capture/image/set" => {
                let mut inner = self.lock();
                let capture = inner.image_capture(param)?;
                let frame = image_ops::decode(bytes)?;
                let none = json!([]);
                let capture = inner.image_put(capture, &frame, "drawn into", Some(param.get("annotationList").unwrap_or(&none)))?;
                Ok(inner.answer(&capture.id))
            }
            "capture/state/set" => {
                let mut inner = self.lock();
                let mut capture = inner.image_capture(param)?;
                let version = param_text(param, "imageVersion");
                if !version.is_empty() && version != capture.image_version {
                    let file = inner.store.version_file(&capture.image_key(), version).ok_or_else(|| not_found("that version of the image is gone"))?;
                    let (width, height) = image_ops::size_of(&std::fs::read(file)?)?;
                    inner.store.head_set(&capture.image_key(), version)?;
                    capture.image_version = version.to_string();
                    capture.width = width;
                    capture.height = height;
                }
                if let Some(list) = param.get("annotationList").and_then(Value::as_array) {
                    capture.annotation_list = list.clone();
                }
                let inner_ref = &mut *inner;
                inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
                Ok(inner.answer(&capture.id))
            }
            "capture/file/delete" => self.capture_file_delete(param),
            "capture/name/set" => {
                let mut inner = self.lock();
                let mut capture = inner.session.capture(param_need(param, "id")?)?.clone();
                capture.name = name_format::name_clean(param_need(param, "name")?);
                let inner_ref = &mut *inner;
                inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
                Ok(inner.answer(&capture.id))
            }
            "capture/save/plan" => {
                let inner = self.lock();
                let capture = inner.image_capture(param)?;
                inner.save_plan(&capture, param_text(param, "format"))
            }
            "capture/save" => self.capture_save(param, bytes),
            "tab/activate" => {
                let mut inner = self.lock();
                let id = param_need(param, "id")?;
                inner.session.capture(id)?;
                if !inner.session.data.tab_list.iter().any(|one| one == id) {
                    return Err(not_found("that tab is closed"));
                }
                inner.session.data.active_id = id.to_string();
                inner.session.write(&inner.store)?;
                Ok(inner.answer(id))
            }
            "tab/move" => {
                let mut inner = self.lock();
                let id = param_need(param, "id")?.to_string();
                let Some(from) = inner.session.data.tab_list.iter().position(|one| *one == id) else { return Err(not_found("that tab is closed")) };
                let to = (param.get("index").and_then(Value::as_u64).unwrap_or(0) as usize).min(inner.session.data.tab_list.len() - 1);
                inner.session.data.tab_list.remove(from);
                inner.session.data.tab_list.insert(to, id.clone());
                inner.session.write(&inner.store)?;
                Ok(inner.answer(&id))
            }
            "tab/close" | "tab/closeOthers" | "tab/closeAll" => {
                let mut inner = self.lock();
                let id_list: Vec<String> = match name {
                    "tab/closeAll" => inner.session.data.tab_list.clone(),
                    "tab/closeOthers" => {
                        let keep = param_need(param, "id")?;
                        inner.session.data.tab_list.iter().filter(|one| *one != keep).cloned().collect()
                    }
                    _ => match param.get("idList").and_then(Value::as_array) {
                        Some(list) => list.iter().filter_map(|one| one.as_str().map(str::to_string)).collect(),
                        None => vec![param_need(param, "id")?.to_string()],
                    },
                };
                let value_by_key = inner.value_by_key();
                let time = name_format::time_text(&inner.zone(&value_by_key).at(Utc::now()));
                let keep_count = number_of(&value_by_key, "tab.closedKeepCount") as usize;
                let inner_ref = &mut *inner;
                inner_ref.session.tab_close(&inner_ref.store, &id_list, &time, keep_count)?;
                Ok(inner.answer(""))
            }
            "tab/restore" => {
                let mut inner = self.lock();
                let inner_ref = &mut *inner;
                let id = inner_ref.session.tab_restore(&inner_ref.store, param.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()))?;
                Ok(inner.answer(&id))
            }
            "closed/clear" => {
                let mut inner = self.lock();
                let inner_ref = &mut *inner;
                inner_ref.session.closed_trim(&inner_ref.store, 0)?;
                inner_ref.session.write(&inner_ref.store)?;
                Ok(inner.answer(""))
            }
            "record/start" => self.record_start(param),
            "record/state" => Ok(self.lock().recording.as_ref().map(|recording| recording.recorder.state()).unwrap_or(Value::Null)),
            "record/pause" => {
                let inner = self.lock();
                let Some(recording) = &inner.recording else { return Err(conflict("nothing is being recorded")) };
                let state = recording.recorder.state();
                let is_paused = param.get("isPaused").and_then(Value::as_bool).unwrap_or(!state["isPaused"].as_bool().unwrap_or(false));
                recording.recorder.pause_set(is_paused);
                Ok(recording.recorder.state())
            }
            "record/stop" => self.record_stop(),
            _ => Err(not_found(format!("there is no api {name}"))),
        }
    }

    fn capture_take(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let value_by_key = inner.value_by_key();
        let mode = param_need(param, "mode")?;
        let screen_list = capture::screen_list()?;
        let rect = match mode {
            "region" => Rect::of(&param["rect"])?,
            "repeat" => inner.session.rect_last().ok_or_else(|| not_found("no rectangle was captured yet"))?,
            "window" => capture::window_front_rect()?,
            "screen" => {
                let id = param_text(param, "screenId");
                let (x, y) = capture::pointer_position();
                let screen = if id.is_empty() { capture::screen_at(&screen_list, x, y) } else { screen_list.iter().find(|screen| screen.id == id) };
                screen.ok_or_else(|| not_found("there is no such screen"))?.rect
            }
            _ => return Err(invalid("a capture is of a region, a screen, a window, or the last rectangle again (repeat)")),
        };
        let rect = rect.clip(&capture::desktop_rect(&screen_list)).ok_or_else(|| invalid("the rectangle is outside every screen"))?;
        let time = Utc::now();
        let with_pointer = param.get("withPointer").and_then(Value::as_bool).unwrap_or_else(|| flag_of(&value_by_key, "capture.isPointerIncluded"));
        let frame = capture::grab(&rect, with_pointer)?;
        if mode == "region" {
            inner.session.data.rect_last = Some(rect.view());
        }
        let capture = inner.capture_new(&frame, if mode == "repeat" { "region" } else { mode }, json!({ "rect": rect.view() }), time, None)?;
        Ok(inner.answer(&capture.id))
    }

    fn capture_add(&self, param: &Value, bytes: &[u8]) -> Result<Value> {
        if bytes.is_empty() {
            return Err(invalid("no image is handed in"));
        }
        let mut inner = self.lock();
        let mode = match param_text(param, "mode") {
            "file" => "file",
            _ => "paste",
        };
        let frame = image_ops::decode(bytes)?;
        let path = param_text(param, "path");
        // a PNG is kept as it came; anything else is kept as a PNG of its pixels
        let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
        let mut capture = inner.capture_new(&frame, mode, if path.is_empty() { json!({}) } else { json!({ "path": path }) }, Utc::now(), is_png.then_some(bytes))?;
        if mode == "file" && !path.is_empty() {
            // a file opened is that file: its name, and Save writes it back where it is
            capture.name = Path::new(path).file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or(capture.name);
            capture.saved = image_format_of(&ext_of(path)).is_ok().then(|| Saved { path: path.to_string(), time: capture.time.clone(), stamp: capture.stamp() });
            let inner_ref = &mut *inner;
            inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        }
        Ok(inner.answer(&capture.id))
    }

    /// every screen read now and held, for a rectangle to be chosen on it while nothing moves
    fn frozen_take(&self) -> Result<Value> {
        let with_pointer = flag_of(&self.lock().value_by_key(), "capture.isPointerIncluded");
        let time = Utc::now();
        let mut list = Vec::new();
        for screen in capture::screen_list()? {
            let frame = capture::grab(&screen.rect, with_pointer)?;
            list.push((screen, Arc::new(frame)));
        }
        let mut inner = self.lock();
        let token = inner.store.id_new();
        let view: Vec<Value> = list
            .iter()
            .map(|(screen, _)| {
                let mut view = screen.view();
                view["file"] = json!(format!("frozen/{token}/{}.bmp", screen.id));
                view
            })
            .collect();
        inner.frozen = Some(Frozen { token: token.clone(), time, list });
        Ok(json!({ "token": token, "screenList": view }))
    }

    /// a rectangle of a held screen (in the pixels of that screen) made a capture; the screens are let go
    fn frozen_crop(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let token = param_need(param, "token")?;
        let Some(frozen) = inner.frozen.take().filter(|frozen| frozen.token == token) else { return Err(not_found("the screens held are gone: capture again")) };
        let screen_id = param_need(param, "screenId")?;
        let Some((screen, frame)) = frozen.list.iter().find(|(screen, _)| screen.id == screen_id) else { return Err(not_found("there is no such screen")) };
        let inside = Rect::of(&param["rect"])?;
        let cut = image_ops::crop(frame, &inside)?;
        let rect = Rect::new(screen.rect.x + inside.x.max(0), screen.rect.y + inside.y.max(0), cut.width, cut.height);
        inner.session.data.rect_last = Some(rect.view());
        let capture = inner.capture_new(&cut, "region", json!({ "rect": rect.view(), "screenId": screen.id }), frozen.time, None)?;
        Ok(inner.answer(&capture.id))
    }

    fn capture_save(&self, param: &Value, bytes: &[u8]) -> Result<Value> {
        let mut inner = self.lock();
        let mut capture = inner.image_capture(param)?;
        let said_path = param_text(param, "path");
        let said_format = param_text(param, "format");
        let path = if said_path.is_empty() { PathBuf::from(inner.save_plan(&capture, said_format)?["path"].as_str().unwrap_or("")) } else { PathBuf::from(said_path) };
        let format = image_format_of(&if !said_format.is_empty() { said_format.to_string() } else { ext_of(&path.to_string_lossy()) })?;
        // what the page drew over the image comes as the whole picture; else the image as it is kept
        let frame = if bytes.is_empty() {
            if !capture.annotation_list.is_empty() {
                return Err(invalid("what is drawn over the image is saved by the page handing the whole picture in"));
            }
            inner.image_read(&capture)?
        } else {
            image_ops::decode(bytes)?
        };
        let value_by_key = inner.value_by_key();
        let written = if format == "jpg" { image_ops::jpeg_encode(&frame, number_of(&value_by_key, "save.jpgQuality").clamp(1.0, 100.0) as u8)? } else { image_ops::png_encode(&frame, false)? };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| external(format!("the folder {} could not be made: {error}", dir.display())))?;
        }
        let temporary = path.with_extension(format!("{format}.part"));
        std::fs::write(&temporary, &written).and_then(|_| std::fs::rename(&temporary, &path)).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            external(format!("{} could not be written: {error}", path.display()))
        })?;
        capture.saved = Some(Saved { path: path.to_string_lossy().to_string(), time: name_format::time_text(&inner.zone(&value_by_key).at(Utc::now())), stamp: capture.stamp() });
        capture.deleted = None;
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        let mut answer = inner.answer(&capture.id);
        answer["path"] = json!(path.to_string_lossy());
        answer["size"] = json!(written.len());
        Ok(answer)
    }

    /// The file a capture was saved to, deleted (into the Recycle Bin on Windows): the capture stays a tab,
    /// its image kept, no longer saved, remembering where its file was; Save writes it there again. A
    /// recording is its file, of which the app keeps no copy: refused.
    fn capture_file_delete(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let id = param_need(param, "id")?;
        let mut capture = inner.session.capture(id)?.clone();
        if capture.kind != "image" {
            return Err(refused("a recording is its file, of which the app keeps no copy: delete it in its folder"));
        }
        let saved = capture.saved.clone().ok_or_else(|| conflict(if capture.deleted.is_some() { "its file is deleted already" } else { "it is not saved" }))?;
        let path = PathBuf::from(&saved.path);
        if !path.is_file() {
            return Err(not_found(format!("{} is no longer there", saved.path)));
        }
        let is_recycled = crate::trash::file_trash(&path)?;
        let value_by_key = inner.value_by_key();
        capture.deleted = Some(Deleted { path: saved.path.clone(), time: name_format::time_text(&inner.zone(&value_by_key).at(Utc::now())), stamp: capture.stamp() });
        capture.saved = None;
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        let mut answer = inner.answer(&capture.id);
        answer["path"] = json!(saved.path);
        answer["isRecycled"] = json!(is_recycled);
        Ok(answer)
    }

    fn record_start(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        if inner.recording.is_some() {
            return Err(conflict("a recording is going already"));
        }
        let value_by_key = inner.value_by_key();
        let screen_list = capture::screen_list()?;
        let rect = Rect::of(&param["rect"])?.clip(&capture::desktop_rect(&screen_list)).ok_or_else(|| invalid("the rectangle is outside every screen"))?;
        let said_format = param_text(param, "format");
        let mut format = RecordFormat::of(if said_format.is_empty() { value_by_key["record.format"].as_str().unwrap_or("mp4") } else { said_format })?;
        if !format.is_available() && said_format.is_empty() {
            format = RecordFormat::Gif;
        }
        let fps = param.get("fps").and_then(Value::as_f64).unwrap_or_else(|| number_of(&value_by_key, "record.fps")).clamp(1.0, f64::from(record::FPS_MAX)) as u32;
        let time = Utc::now();
        let number = inner.session.data.number + 1;
        let name = inner.name_make(&value_by_key, time, &NameVars { number, width: rect.width, height: rect.height, mode: "record".into() });
        let dir = inner.save_dir(&value_by_key);
        let mut path = dir.join(format!("{name}.{}", format.ext()));
        let mut count = 1;
        while path.exists() {
            count += 1;
            path = dir.join(format!("{name}_{count}.{}", format.ext()));
        }
        let with_pointer = param.get("withPointer").and_then(Value::as_bool).unwrap_or_else(|| flag_of(&value_by_key, "record.isPointerIncluded"));
        let recorder = Recorder::start(RecordOption { rect, fps, with_pointer, format, path, bitrate_mbps: 0.0 })?;
        let state = recorder.state();
        inner.recording = Some(Recording { recorder, name, number, time });
        Ok(state)
    }

    /// the recording ended: its file is closed, and it is a tab
    fn record_stop(&self) -> Result<Value> {
        let mut inner = self.lock();
        let Some(recording) = inner.recording.take() else { return Err(conflict("nothing is being recorded")) };
        let done = recording.recorder.stop()?;
        let value_by_key = inner.value_by_key();
        let time = name_format::time_text(&inner.zone(&value_by_key).at(recording.time));
        let path = done["path"].as_str().unwrap_or("").to_string();
        let capture = Capture {
            id: inner.store.id_new(),
            kind: "record".into(),
            name: recording.name,
            number: recording.number,
            time: time.clone(),
            mode: "record".into(),
            width: done["rect"]["width"].as_u64().unwrap_or(0) as u32,
            height: done["rect"]["height"].as_u64().unwrap_or(0) as u32,
            source: json!({ "rect": done["rect"] }),
            saved: Some(Saved { path, time, stamp: String::new() }),
            record: Some(done),
            ..Capture::default()
        };
        inner.session.data.number = recording.number;
        let inner_ref = &mut *inner;
        inner_ref.session.tab_add(&inner_ref.store, capture.clone())?;
        Ok(inner.answer(&capture.id))
    }

    /// whether a recording is going
    pub fn is_recording(&self) -> bool {
        self.lock().recording.is_some()
    }

    /// a file of the core by its place
    pub fn file_get(&self, place: &str) -> Result<FileGot> {
        let part_list: Vec<&str> = place.trim_matches('/').split('/').collect();
        let inner = self.lock();
        match part_list.as_slice() {
            ["capture", id, version] => {
                let capture = inner.session.capture(id)?;
                let version = version.split('.').next().unwrap_or("");
                let file = inner.store.version_file(&capture.image_key(), version).ok_or_else(|| not_found("that image is gone"))?;
                Ok(FileGot::Path("image/png".into(), file))
            }
            ["frozen", token, file] => {
                let screen_id = file.split('.').next().unwrap_or("");
                let frame = inner.frozen.as_ref().filter(|frozen| frozen.token == *token).and_then(|frozen| frozen.list.iter().find(|(screen, _)| screen.id == screen_id)).map(|(_, frame)| Arc::clone(frame));
                drop(inner);
                let frame = frame.ok_or_else(|| not_found("the screens held are gone"))?;
                Ok(FileGot::Bytes("image/bmp".into(), Arc::new(image_ops::bmp_encode(&frame))))
            }
            ["record", id] => {
                let capture = inner.session.capture(id)?;
                let path = capture.record.as_ref().and_then(|record| record["path"].as_str()).ok_or_else(|| not_found("that is no recording"))?;
                if !Path::new(path).is_file() {
                    return Err(not_found(format!("{path} is gone")));
                }
                Ok(FileGot::Path(content_type_of(&ext_of(path)).into(), PathBuf::from(path)))
            }
            _ => Err(not_found(format!("there is no file {place}"))),
        }
    }
}
