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
//! data/inspect { path }          (a folder for the data: what it holds; the change itself is the window's)
//! hotkey/get    hotkey/set { bindingList }
//! session/get
//! capture/take { mode: region | screen | window | repeat, rect?, screenId? }
//! capture/open { path }          capture/add { mode, name? } + bytes (an image pasted or dropped)
//! frozen/take                    frozen/crop { token, rect, screenId? }     frozen/drop { token }
//!                                (rect: of the desktop, across screens; with screenId, of that screen)
//! capture/crop { id, rect, annotationList? }        capture/resize { id, width, height, annotationList? }
//! capture/image/set { id, annotationList? } + bytes   (what is drawn made part of the image)
//! capture/state/set { id, imageVersion?, annotationList? }     (undo, redo, a shape drawn)
//! capture/save/plan { id, format? }                 capture/save { id, path?, format? } (+ bytes)
//! capture/name/set { id, name }                    capture/file/delete { id }   (its saved file; the capture stays)
//! capture/forget { id }          (a picture forgets its file, the file left as it is; a recording leaves the app)
//! capture/blank { width, height, color, grid?: none | dots | lines, gridSize? }   (a whiteboard: a picture of one color)
//! image/encode { format: png, colorCount? } + bytes   (a PNG of the picture handed in, of fewer colors: base64)
//! capture/compress/apply { id, mode: replace | new, format: jpg | webp | png, path?, suffix? } + bytes (the file as it is written)
//! capture/send/plan { idList, folder, mode: move | copy }   (what sending to a folder would do; files of the same name there)
//! capture/send { id, folder, mode, onClash?: replace | both | skip } (+ bytes: the picture as it is seen)
//! folder/list { path }   folder/make { parent, name }   folder/places   folder/search { text, limit? }   (a folder found through File Search)
//! fileSearch/state       fileSearch/start
//! capture/video/info { id }      capture/videoEdit/set { id, edit }   capture/video/apply { id, mode: replace | new, path? }
//! tab/activate { id }   tab/move { id, index }   tab/close { id | idList }   tab/closeOthers { id }
//! tab/closeAll          tab/restore { id? }      closed/clear
//! tab/release { id | idList }   (closed or open; a file holds it: gone, else into the trash)
//! trash/restore { id }   trash/delete { id | idList }   trash/clear
//! record/start { rect, format?, fps? }   record/pause { isPaused }   record/state   record/stop
//! record/move { x, y }           (the rectangle recorded moved while it records, kept on the desktop)
//! ```
//!
//! What changes the tabs answers `{ id?, session }`: the session as it is after it. A file of the
//! core is read by its place (`file_get`): `capture/{id}/{version}`, `frozen/{token}/{screenId}.bmp`,
//! `record/{id}`, `send/{token}/{index}` (a picture of the same name in a folder sent to, to compare).

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::capture::{self, Frame, Rect, Screen};
use crate::command::{command_list_view, command_of};
use crate::config::{flag_of, number_of, text_of};
use crate::error::{CODE_OK, Error, Result, conflict, external, invalid, not_found};
use crate::hotkey::{self, Binding, KeyMap};
use crate::edit_file;
use crate::image_ops;
use crate::name_format::{self, NameVars, Zone};
use crate::record::{self, RecordFormat, RecordOption, Recorder};
use crate::session::{Capture, Deleted, KIND_IMAGE, Released, Saved, Session};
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
    /// the pictures of the same name a plan of sending found, shown beside the captures: `(token, paths)`
    send_preview: Option<(String, Vec<PathBuf>)>,
}

pub struct Api {
    inner: Mutex<Inner>,
    data_dir: PathBuf,
    location: Mutex<Location>,
}

/// where the data folder comes from, as the one who opened the core says (the window): `app/info`,
/// `data/inspect`
#[derive(Debug, Clone, Default)]
pub struct Location {
    /// the folder the data is in when nothing else is said (beside the exe; a debug build: data-dev)
    pub default_dir: PathBuf,
    /// the path as a person typed it ('' : the default folder)
    pub said: String,
    /// named by SCAP_DATA_DIR: not changed from the app
    pub is_fixed: bool,
    /// what was wrong with the place said, when the default folder was taken instead
    pub problem: String,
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
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// whether two paths name the same file: the same once made whole, else the same text (on Windows
/// whatever the case of its letters and the way of its slashes)
fn path_same(one: &str, other: &str) -> bool {
    if let (Ok(a), Ok(b)) = (std::fs::canonicalize(one), std::fs::canonicalize(other)) {
        return a == b;
    }
    if cfg!(windows) { one.replace('/', "\\").eq_ignore_ascii_case(&other.replace('/', "\\")) } else { one == other }
}

/// when a file was changed last, in ms since 1970
fn mtime_ms_of(meta: &std::fs::Metadata) -> Option<i64> {
    meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|since| since.as_millis() as i64)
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

/// png | jpg | webp, by what is said: `jpeg` is `jpg`. A WebP is written by the core with nothing lost
/// (a smaller one, with loss, comes from the page: the compress mode)
fn image_format_of(text: &str) -> Result<&'static str> {
    match text.to_lowercase().as_str() {
        "png" => Ok("png"),
        "jpg" | "jpeg" => Ok("jpg"),
        "webp" => Ok("webp"),
        other => Err(invalid(format!("an image is saved as png, jpg or webp, not \"{other}\""))),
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

    /// the image of a capture as it is kept: the bytes of its PNG
    fn image_png(&self, capture: &Capture) -> Result<Vec<u8>> {
        let file = self.store.version_file(&capture.image_key(), &capture.image_version).ok_or_else(|| not_found(format!("the image of {} is gone", capture.name)))?;
        Ok(std::fs::read(file)?)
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

    /// The picture of a capture written into a file (`format`: png | jpg): the one the page drew when it
    /// hands it in (`bytes`: the shapes drawn over the image), else the image as it is kept; a PNG keeps
    /// the drawing when a person asked for it. Answers the size written and whether the drawing is kept.
    fn picture_write(&self, capture: &Capture, path: &Path, format: &str, bytes: &[u8]) -> Result<(usize, bool)> {
        let frame = if bytes.is_empty() {
            if !capture.annotation_list.is_empty() {
                return Err(invalid("what is drawn over the image is saved by the page handing the whole picture in"));
            }
            self.image_read(capture)?
        } else {
            image_ops::decode(bytes)?
        };
        let value_by_key = self.value_by_key();
        let mut written = match format {
            "jpg" => image_ops::jpeg_encode(&frame, number_of(&value_by_key, "save.jpgQuality").clamp(1.0, 100.0) as u8)?,
            "webp" => image_ops::webp_encode(&frame)?,
            _ => image_ops::png_encode(&frame, false)?,
        };
        // the drawing kept in the PNG, to be edited again when it is opened (edit_file.rs): asked for, and
        // only where shapes are drawn (a picture alone is its own file)
        let is_edit_kept = format == "png" && flag_of(&value_by_key, "save.isEditKept") && !capture.annotation_list.is_empty();
        if is_edit_kept {
            let image = self.image_png(capture)?;
            let document = edit_file::document_make(&serde_json::to_value(capture).unwrap_or(Value::Null), &capture.annotation_list, &image, &frame);
            written = edit_file::png_with_edit(&written, &document)?;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| external(format!("the folder {} could not be made: {error}", dir.display())))?;
        }
        let temporary = path.with_extension(format!("{format}.part"));
        std::fs::write(&temporary, &written).and_then(|_| std::fs::rename(&temporary, path)).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            external(format!("{} could not be written: {error}", path.display()))
        })?;
        Ok((written.len(), is_edit_kept))
    }

    /// a capture bound to the file it was just written to, as it is now
    fn saved_set(&self, capture: &mut Capture, path: &Path) {
        let value_by_key = self.value_by_key();
        capture.saved = Some(Saved { path: path.to_string_lossy().to_string(), time: name_format::time_text(&self.zone(&value_by_key).at(Utc::now())), stamp: capture.stamp() });
        capture.deleted = None;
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
        // a file name format of the first versions (bare tokens) written once in the syntax of ${…}
        if let Some(upgraded) = store.config_get()["value"]["save.nameFormat"].as_str().and_then(name_format::format_upgrade) {
            store.config_set("save.nameFormat", &json!(upgraded))?;
        }
        let value_by_key = store.config_get()["value"].clone();
        let keep_count = number_of(&value_by_key, "tab.closedKeepCount") as usize;
        if session.data.closed_list.len() > keep_count {
            let time = name_format::time_text(&Zone::parse(&text_of(&value_by_key, "save.zone")).unwrap_or(Zone::Local).at(Utc::now()));
            session.closed_trim(&store, &time, keep_count)?;
            session.write(&store)?;
        }
        // what was in the trash longer than a person wants it kept
        session.trash_trim(&store, number_of(&value_by_key, "trash.keepDays").max(1.0), Utc::now())?;
        Ok(Api { inner: Mutex::new(Inner { store, session, frozen: None, recording: None, send_preview: None }), data_dir: data_dir.to_path_buf(), location: Mutex::new(Location { default_dir: data_dir.to_path_buf(), ..Location::default() }) })
    }

    /// where the data folder comes from (the window says it after opening the core)
    pub fn location_set(&self, location: Location) {
        *self.location.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = location;
    }

    pub fn location(&self) -> Location {
        self.location.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// a folder a person may move the data to: what was typed read (`''`: the default folder), what it holds
    fn data_inspect(&self, said: &str) -> Result<Value> {
        let location = self.location();
        let path = if said.trim().is_empty() { location.default_dir.clone() } else { crate::data_dir::path_expand(said)? };
        let mut answer = crate::data_dir::inspect(&path);
        answer["path"] = json!(path.to_string_lossy());
        answer["isDefault"] = json!(path == location.default_dir);
        answer["isCurrent"] = json!(path == self.data_dir);
        answer["isInsideData"] = json!(path.starts_with(self.data_dir.join(crate::data_dir::WORKSPACE)));
        answer["current"] = crate::data_dir::inspect(&self.data_dir);
        Ok(answer)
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
                "name": APP_NAME, "version": APP_VERSION, "isCaptureReal": capture::is_real(), "recordFormatList": record::format_list(), "delayList": crate::config::DELAY_LIST,
                "dataDir": self.data_dir.to_string_lossy(), "workspaceDir": self.lock().store.workspace_dir().to_string_lossy(), "platform": std::env::consts::OS,
                "dataDirSaid": self.location().said, "defaultDataDir": self.location().default_dir.to_string_lossy(), "isDataDirFixed": self.location().is_fixed, "dataDirProblem": self.location().problem,
            })),
            "data/inspect" => self.data_inspect(param_text(param, "path")),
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
            "capture/open" => self.capture_open(param),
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
            "image/encode" => {
                use base64::Engine;
                let frame = image_ops::decode(bytes)?;
                let color_count = param.get("colorCount").and_then(Value::as_u64).unwrap_or(0) as usize;
                let (written, used) = if color_count == 0 { (image_ops::png_encode(&frame, false)?, 0) } else { image_ops::png_palette_encode(&frame, color_count)? };
                Ok(json!({ "base64": base64::engine::general_purpose::STANDARD.encode(&written), "size": written.len(), "width": frame.width, "height": frame.height, "colorCount": used }))
            }
            "capture/compress/apply" => self.capture_compress_apply(param, bytes),
            "capture/blank" => self.capture_blank(param),
            "capture/send/plan" => self.capture_send_plan(param),
            "capture/send" => self.capture_send(param, bytes),
            "folder/list" => crate::folder::list(param_need(param, "path")?),
            "folder/make" => crate::folder::make(param_need(param, "parent")?, param_text(param, "name")),
            "folder/places" => {
                let inner = self.lock();
                let save_dir = inner.save_dir(&inner.value_by_key());
                Ok(json!({ "placeList": crate::folder::place_list(&inner.session.data.folder_recent_list, &save_dir) }))
            }
            "folder/search" => crate::file_search::folder_search(param_text(param, "text"), param.get("limit").and_then(Value::as_u64).unwrap_or(200)),
            "fileSearch/state" => {
                let state = crate::file_search::state();
                // where it runs from, remembered to start it again
                if let Some(exe) = state["exe"].as_str().filter(|exe| !exe.is_empty()) {
                    let mut inner = self.lock();
                    if inner.session.data.file_search_exe != exe {
                        inner.session.data.file_search_exe = exe.to_string();
                        let inner_ref = &mut *inner;
                        inner_ref.session.write(&inner_ref.store)?;
                    }
                }
                let mut state = state;
                state["isStartable"] = json!(!self.lock().session.data.file_search_exe.is_empty());
                Ok(state)
            }
            "fileSearch/start" => {
                let exe = self.lock().session.data.file_search_exe.clone();
                crate::file_search::start(&exe)
            }
            "capture/forget" => {
                let mut inner = self.lock();
                let id = param_need(param, "id")?.to_string();
                let mut capture = inner.session.capture(&id)?.clone();
                let inner_ref = &mut *inner;
                if capture.kind == "record" {
                    inner_ref.session.forget(&inner_ref.store, &id)?;
                    let mut answer = inner.answer("");
                    answer["isRemoved"] = json!(true);
                    return Ok(answer);
                }
                let Some(saved) = capture.saved.take() else { return Err(conflict("it is bound to no file")) };
                capture.deleted = None;
                inner_ref.session.capture_write(&inner_ref.store, capture)?;
                let mut answer = inner.answer(&id);
                answer["path"] = json!(saved.path);
                Ok(answer)
            }
            "capture/videoEdit/set" => {
                let mut inner = self.lock();
                let mut capture = inner.session.capture(param_need(param, "id")?)?.clone();
                if capture.kind != "record" {
                    return Err(invalid("a picture has no video to edit"));
                }
                capture.video_edit = param.get("edit").filter(|edit| !edit.is_null()).cloned();
                let inner_ref = &mut *inner;
                inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
                Ok(inner.answer(&capture.id))
            }
            "capture/video/info" => {
                let capture = self.lock().session.capture(param_need(param, "id")?)?.clone();
                let path = capture.saved.as_ref().map(|saved| PathBuf::from(&saved.path)).filter(|path| path.is_file()).ok_or_else(|| not_found("the video's file is not there"))?;
                record::trim::video_info(&path)
            }
            "capture/video/apply" => self.video_apply(param),
            "capture/name/set" => self.capture_rename(param),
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
                let value_by_key = inner.value_by_key();
                let time = name_format::time_text(&inner.zone(&value_by_key).at(Utc::now()));
                let inner_ref = &mut *inner;
                inner_ref.session.closed_trim(&inner_ref.store, &time, 0)?;
                inner_ref.session.write(&inner_ref.store)?;
                Ok(inner.answer(""))
            }
            "tab/release" => {
                let mut inner = self.lock();
                let id_list: Vec<String> = match param.get("idList").and_then(Value::as_array) {
                    Some(list) => list.iter().filter_map(|one| one.as_str().map(str::to_string)).collect(),
                    None => vec![param_need(param, "id")?.to_string()],
                };
                let value_by_key = inner.value_by_key();
                let time = name_format::time_text(&inner.zone(&value_by_key).at(Utc::now()));
                let inner_ref = &mut *inner;
                let mut released_list = Vec::new();
                for id in &id_list {
                    let name = inner_ref.session.capture(id).map(|capture| capture.name.clone()).unwrap_or_default();
                    if let Some(released) = inner_ref.session.release(&inner_ref.store, id, &time)? {
                        released_list.push(json!({ "id": id, "name": name, "to": if released == Released::Trash { "trash" } else { "gone" } }));
                    }
                }
                inner_ref.session.trash_trim(&inner_ref.store, number_of(&value_by_key, "trash.keepDays").max(1.0), Utc::now())?;
                inner_ref.session.write(&inner_ref.store)?;
                let mut answer = inner.answer("");
                answer["releasedList"] = json!(released_list);
                answer["keepDays"] = value_by_key["trash.keepDays"].clone();
                Ok(answer)
            }
            "trash/restore" => {
                let mut inner = self.lock();
                let id = param_need(param, "id")?.to_string();
                let inner_ref = &mut *inner;
                inner_ref.session.trash_restore(&inner_ref.store, &id)?;
                Ok(inner.answer(&id))
            }
            "trash/delete" | "trash/clear" => {
                let mut inner = self.lock();
                let id_list: Option<Vec<String>> = if name == "trash/clear" {
                    None
                } else {
                    Some(match param.get("idList").and_then(Value::as_array) {
                        Some(list) => list.iter().filter_map(|one| one.as_str().map(str::to_string)).collect(),
                        None => vec![param_need(param, "id")?.to_string()],
                    })
                };
                let inner_ref = &mut *inner;
                let count = inner_ref.session.trash_delete(&inner_ref.store, id_list.as_deref())?;
                let mut answer = inner.answer("");
                answer["count"] = json!(count);
                Ok(answer)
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
            "record/move" => {
                let mut inner = self.lock();
                let Some(recording) = inner.recording.as_mut() else { return Err(conflict("nothing is being recorded")) };
                let rect = recording.recorder.rect;
                // kept on the desktop: the rectangle holding every screen (what lies between screens is black)
                let desktop = capture::desktop_rect(&capture::screen_list()?);
                let x = param.get("x").and_then(Value::as_i64).ok_or_else(|| invalid("x is not said"))? as i32;
                let y = param.get("y").and_then(Value::as_i64).ok_or_else(|| invalid("y is not said"))? as i32;
                let x = x.clamp(desktop.x, (desktop.right() - rect.width as i32).max(desktop.x));
                let y = y.clamp(desktop.y, (desktop.bottom() - rect.height as i32).max(desktop.y));
                recording.recorder.move_to(x, y);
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

    /// A file opened as a tab (File › Open, a file dropped on the window): a file a tab holds already
    /// shows that tab (a closed one is reopened); what is no picture this app reads (PNG, JPEG, BMP), or
    /// is broken, is refused and no tab is made. A PNG keeping a drawing (edit_file.rs) whose pixels are
    /// still those it was saved with opens as that drawing, its shapes to be edited again; changed since
    /// by another program, it opens as a plain picture and says why (`editWhyNot`). Answers `found`:
    /// `tab` | `closed` | `` (opened), and `isEditRestored`.
    fn capture_open(&self, param: &Value) -> Result<Value> {
        let path = param_need(param, "path")?;
        {
            let mut inner = self.lock();
            let same = |held: &str| path_same(held, path);
            let held_by = |capture: &Capture| capture.saved.as_ref().is_some_and(|saved| same(&saved.path)) || capture.source["path"].as_str().is_some_and(same);
            if let Some(id) = inner.session.data.tab_list.iter().find(|id| inner.session.capture(id).is_ok_and(held_by)).cloned() {
                inner.session.data.active_id = id.clone();
                inner.session.write(&inner.store)?;
                let mut answer = inner.answer(&id);
                answer["found"] = json!("tab");
                return Ok(answer);
            }
            if let Some(id) = inner.session.data.closed_list.iter().map(|closed| closed.id.clone()).find(|id| inner.session.capture(id).is_ok_and(held_by)) {
                let inner_ref = &mut *inner;
                inner_ref.session.tab_restore(&inner_ref.store, Some(&id))?;
                let mut answer = inner.answer(&id);
                answer["found"] = json!("closed");
                return Ok(answer);
            }
        }
        let file_name = Path::new(path).file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
        let bytes = std::fs::read(path).map_err(|error| not_found(format!("{path} could not be read: {error}")))?;
        match image::guess_format(&bytes) {
            Ok(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Bmp | image::ImageFormat::WebP) => {}
            _ => return Err(invalid(format!("{file_name} is not a picture this app opens: PNG, JPEG, WebP or BMP"))),
        }
        let frame = image_ops::decode(&bytes).map_err(|error| invalid(format!("{file_name} is broken: {}", error.message)))?;
        let edit = edit_file::edit_of_png(&bytes);
        let mut edit_why_not = String::new();
        if let Ok(Some(document)) = &edit {
            if document["pictureHash"].as_str() == Some(edit_file::picture_hash(&frame).as_str()) {
                if let Ok(answer) = self.capture_open_edit(path, document) {
                    return Ok(answer);
                }
                edit_why_not = "unreadable".into();
            } else {
                edit_why_not = "changed".into();
            }
        } else if edit.is_err() {
            edit_why_not = "unreadable".into();
        }
        let mut answer = self.capture_add(&json!({ "mode": "file", "path": path }), &bytes)?;
        answer["found"] = json!("");
        if !edit_why_not.is_empty() {
            answer["editWhyNot"] = json!(edit_why_not);
        }
        Ok(answer)
    }

    /// a PNG keeping a drawing opened as it: the picture under the shapes, the shapes, bound to the file
    fn capture_open_edit(&self, path: &str, document: &Value) -> Result<Value> {
        let image = edit_file::image_of(document)?;
        let base = image_ops::decode(&image)?;
        let annotation_list = document["annotationList"].as_array().cloned().ok_or_else(|| invalid("the drawing in the file holds no shapes"))?;
        let mut inner = self.lock();
        let time = document["time"].as_str().and_then(name_format::time_parse).unwrap_or_else(Utc::now);
        let mut capture = inner.capture_new(&base, "file", json!({ "path": path, "isEdit": true }), time, Some(&image))?;
        capture.name = Path::new(path).file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or(capture.name);
        capture.annotation_list = annotation_list;
        capture.saved = Some(Saved { path: path.to_string(), time: capture.time.clone(), stamp: capture.stamp() });
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        let mut answer = inner.answer(&capture.id);
        answer["found"] = json!("");
        answer["isEditRestored"] = json!(true);
        Ok(answer)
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

    /// A rectangle of the held screens made a capture; the screens are let go. The rectangle is of the
    /// desktop (its pixels, as the screens stand side by side), so it may reach across screens: each
    /// screen's part is cut from what it held, what lies between screens is black. With `screenId` it is
    /// of that screen alone, in its own pixels.
    fn frozen_crop(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let token = param_need(param, "token")?;
        let Some(frozen) = inner.frozen.take().filter(|frozen| frozen.token == token) else { return Err(not_found("the screens held are gone: capture again")) };
        let said = Rect::of(&param["rect"])?;
        let screen_id = param_text(param, "screenId");
        let rect = if screen_id.is_empty() {
            said
        } else {
            let Some((screen, _)) = frozen.list.iter().find(|(screen, _)| screen.id == screen_id) else { return Err(not_found("there is no such screen")) };
            said.clip(&Rect::new(0, 0, screen.rect.width, screen.rect.height)).map(|inside| Rect::new(screen.rect.x + inside.x, screen.rect.y + inside.y, inside.width, inside.height)).ok_or_else(|| invalid("the rectangle holds no pixel of the screen"))?
        };
        let screen_list: Vec<Screen> = frozen.list.iter().map(|(screen, _)| screen.clone()).collect();
        let rect = rect.clip(&capture::desktop_rect(&screen_list)).ok_or_else(|| invalid("the rectangle is outside every screen"))?;
        let part_list: Vec<(Rect, &Frame)> = frozen.list.iter().map(|(screen, frame)| (screen.rect, frame.as_ref())).collect();
        let cut = image_ops::compose(&part_list, &rect)?;
        // the screen holding the most of it
        let screen_id = screen_list.iter().max_by_key(|screen| screen.rect.clip(&rect).map(|inside| u64::from(inside.width) * u64::from(inside.height)).unwrap_or(0)).map(|screen| screen.id.clone()).unwrap_or_default();
        inner.session.data.rect_last = Some(rect.view());
        let capture = inner.capture_new(&cut, "region", json!({ "rect": rect.view(), "screenId": screen_id }), frozen.time, None)?;
        Ok(inner.answer(&capture.id))
    }

    fn capture_save(&self, param: &Value, bytes: &[u8]) -> Result<Value> {
        let mut inner = self.lock();
        let mut capture = inner.image_capture(param)?;
        let said_path = param_text(param, "path");
        let said_format = param_text(param, "format");
        let path = if said_path.is_empty() { PathBuf::from(inner.save_plan(&capture, said_format)?["path"].as_str().unwrap_or("")) } else { PathBuf::from(said_path) };
        let format = image_format_of(&if !said_format.is_empty() { said_format.to_string() } else { ext_of(&path.to_string_lossy()) })?;
        let (size, is_edit_kept) = inner.picture_write(&capture, &path, format, bytes)?;
        inner.saved_set(&mut capture, &path);
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        let mut answer = inner.answer(&capture.id);
        answer["path"] = json!(path.to_string_lossy());
        answer["size"] = json!(size);
        answer["isEditKept"] = json!(is_edit_kept);
        Ok(answer)
    }

    /// A whiteboard (doc/scap_core.md#a-whiteboard): a new capture of one color (`#rrggbb`), a grid drawn on
    /// it when asked (dots or lines `gridSize` apart), to be drawn over; a tab like any other, of mode
    /// `whiteboard`. Its sides are 16 to 16384 pixels, its pixels 64 million at most.
    fn capture_blank(&self, param: &Value) -> Result<Value> {
        let side = |key: &str| param.get(key).and_then(Value::as_u64).filter(|side| (16..=16_384).contains(side)).map(|side| side as u32).ok_or_else(|| invalid(format!("{key} is 16 to 16384 pixels")));
        let (width, height) = (side("width")?, side("height")?);
        if u64::from(width) * u64::from(height) > 64_000_000 {
            return Err(invalid("a whiteboard holds 64 million pixels at most"));
        }
        let said = param_text(param, "color").trim_start_matches('#');
        let channel = |at: usize| said.get(at..at + 2).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        let rgb = match (said.len(), channel(0), channel(2), channel(4)) {
            (6, Some(r), Some(g), Some(b)) => [r, g, b],
            (0, ..) => [255, 255, 255],
            _ => return Err(invalid("a color is #rrggbb")),
        };
        let spacing = param.get("gridSize").and_then(Value::as_u64).unwrap_or(24).clamp(4, 1000) as u32;
        let grid = match param_text(param, "grid") {
            "dots" => Some((image_ops::Grid::Dots, spacing)),
            "lines" => Some((image_ops::Grid::Lines, spacing)),
            "" | "none" => None,
            other => return Err(invalid(format!("a grid is dots, lines or none, not \"{other}\""))),
        };
        let frame = image_ops::blank(width, height, rgb, grid);
        let mut inner = self.lock();
        let source = json!({ "whiteboard": { "color": format!("#{said}"), "grid": param_text(param, "grid"), "gridSize": spacing } });
        let capture = inner.capture_new(&frame, "whiteboard", source, Utc::now(), None)?;
        Ok(inner.answer(&capture.id))
    }

    /// A picture compressed (doc/scap_core.md#compressed): `bytes` are the file as it is written, made by
    /// the page (JPEG, WebP) or by `image/encode` (a PNG of fewer colors), never encoded again here.
    ///
    /// - `replace` (in place): the capture's file is that file. Same folder and name; another format
    ///   changes its extension (`name.png` becomes `name.jpg`) and the old file goes to the Recycle Bin.
    ///   Never saved: written into the save folder. The capture's image becomes those pixels (a version of
    ///   its own: undone, the picture comes back, its file stays as written), what was drawn over it in them.
    /// - `new`: written at `path` (the person chose it: written over), else beside the capture's file as
    ///   `{name}_{suffix}.{ext}` under a free name; it opens as a tab of its own, bound to it.
    fn capture_compress_apply(&self, param: &Value, bytes: &[u8]) -> Result<Value> {
        let format = match param_text(param, "format") {
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            "png" => "png",
            other => return Err(invalid(format!("a picture is compressed as jpg, webp or png, not \"{other}\""))),
        };
        let frame = image_ops::decode(bytes)?;
        let mut inner = self.lock();
        let mut capture = inner.image_capture(param)?;
        let bound = capture.saved.as_ref().map(|saved| saved.path.clone()).or_else(|| capture.deleted.as_ref().map(|deleted| deleted.path.clone()));
        let dir = match &bound {
            Some(path) => Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default(),
            None => inner.save_dir(&inner.value_by_key()),
        };
        let write = |path: &Path| -> Result<()> {
            std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|error| external(format!("{} could not be made: {error}", path.display())))?;
            let temporary = path.with_extension(format!("{format}.part"));
            std::fs::write(&temporary, bytes).and_then(|_| std::fs::rename(&temporary, path)).map_err(|error| {
                let _ = std::fs::remove_file(&temporary);
                external(format!("{} could not be written: {error}", path.display()))
            })
        };
        match param_text(param, "mode") {
            "replace" => {
                let stem = bound.as_deref().and_then(|path| Path::new(path).file_stem()).map(|stem| stem.to_string_lossy().to_string()).unwrap_or_else(|| capture.name.clone());
                let path = match &bound {
                    Some(_) => dir.join(format!("{stem}.{format}")),
                    None => common_system::file_name_free(&dir, &format!("{stem}.{format}")),
                };
                let old = bound.as_ref().map(PathBuf::from).filter(|old| old.is_file() && !common_system::file_same(old, &path));
                // another file of that name there (name.jpg beside name.png) is never written over
                if path.exists() && !bound.as_ref().is_some_and(|bound| common_system::file_same(Path::new(bound), &path)) {
                    return Err(conflict(format!("{} is there already: save as a new image instead", path.display())));
                }
                write(&path)?;
                let mut old_text = String::new();
                if let Some(old) = old {
                    crate::trash::file_trash(&old)?;
                    old_text = old.to_string_lossy().to_string();
                    if capture.source["path"].as_str() == Some(old_text.as_str()) {
                        capture.source["path"] = json!(path.to_string_lossy());
                    }
                }
                capture = inner.image_put(capture, &frame, "compressed", Some(&json!([])))?;
                inner.saved_set(&mut capture, &path);
                let inner_ref = &mut *inner;
                inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
                let mut answer = inner.answer(&capture.id);
                answer["path"] = json!(path.to_string_lossy());
                answer["size"] = json!(bytes.len());
                answer["oldPath"] = json!(old_text);
                Ok(answer)
            }
            "new" => {
                let said = param_text(param, "path");
                let path = if said.is_empty() {
                    let suffix = name_format::name_clean(param_text(param, "suffix"));
                    common_system::file_name_free(&dir, &format!("{}{}.{format}", capture.name, if suffix.is_empty() { String::new() } else { format!("_{suffix}") }))
                } else {
                    PathBuf::from(said)
                };
                write(&path)?;
                let path_text = path.to_string_lossy().to_string();
                let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
                let mut made = inner.capture_new(&frame, "file", json!({ "path": path_text, "compressedFrom": capture.id }), Utc::now(), is_png.then_some(bytes))?;
                made.name = path.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or(made.name);
                made.saved = Some(Saved { path: path_text.clone(), time: made.time.clone(), stamp: made.stamp() });
                let inner_ref = &mut *inner;
                inner_ref.session.capture_write(&inner_ref.store, made.clone())?;
                let mut answer = inner.answer(&made.id);
                answer["path"] = json!(path_text);
                answer["size"] = json!(bytes.len());
                Ok(answer)
            }
            _ => Err(invalid("a picture compressed is saved in place (replace) or as a new image (new)")),
        }
    }

    /// the folder captures are sent to: one that is there
    fn send_folder(param: &Value) -> Result<PathBuf> {
        let folder = PathBuf::from(param_need(param, "folder")?);
        if !folder.is_dir() {
            return Err(not_found(format!("the folder {} is not there", folder.display())));
        }
        Ok(folder)
    }

    /// What sending captures to a folder would do (doc/scap_core.md#sent-to-a-folder), each:
    /// `{ id, name, kind, action: move | copy | save, from?, to, fileName, isChanged, coming, clash?, bothPath, problem? }`.
    /// `clash`: a file of the same name is there (`{ path, size, mtimeMs, width?, height?, preview? }`),
    /// to be replaced, kept beside (`bothPath`) or skipped; `preview`: its place to be read (a picture).
    fn capture_send_plan(&self, param: &Value) -> Result<Value> {
        let folder = Api::send_folder(param)?;
        let mode = if param_text(param, "mode") == "copy" { "copy" } else { "move" };
        let id_list: Vec<String> = param["idList"].as_array().into_iter().flatten().filter_map(|id| id.as_str().map(String::from)).collect();
        if id_list.is_empty() {
            return Err(invalid("idList names the captures sent"));
        }
        let mut inner = self.lock();
        let ext = image_format_of(&text_of(&inner.value_by_key(), "save.format")).unwrap_or("png");
        let token = inner.store.id_new();
        let mut preview_list = Vec::new();
        let mut item_list = Vec::new();
        for id in &id_list {
            let capture = inner.session.capture(id)?.clone();
            let from = capture.saved.as_ref().map(|saved| PathBuf::from(&saved.path)).filter(|path| path.is_file());
            let file_name = match &from {
                Some(from) => from.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default(),
                None => format!("{}.{ext}", capture.name),
            };
            let to = folder.join(&file_name);
            let action = if from.is_some() { mode } else { "save" };
            let coming_meta = from.as_ref().and_then(|from| std::fs::metadata(from).ok());
            let mut item = json!({
                "id": capture.id, "name": capture.name, "kind": capture.kind, "action": action, "fileName": file_name,
                "from": from.as_ref().map(|from| from.to_string_lossy().to_string()), "to": to.to_string_lossy(),
                "isChanged": capture.kind == "image" && capture.is_dirty(),
                "coming": { "size": coming_meta.as_ref().map(|meta| meta.len()), "mtimeMs": coming_meta.as_ref().and_then(mtime_ms_of), "width": capture.width, "height": capture.height },
                "clash": Value::Null,
            });
            if capture.kind != "image" && from.is_none() {
                item["problem"] = json!("its file is no longer there");
            } else if from.as_ref().is_some_and(|from| common_system::file_same(from, &to)) {
                item["problem"] = json!("it is in that folder already");
            } else if let Ok(meta) = std::fs::metadata(&to) {
                let mut clash = json!({ "path": to.to_string_lossy(), "size": meta.len(), "mtimeMs": mtime_ms_of(&meta), "isDir": meta.is_dir() });
                if meta.is_file() && matches!(ext_of(&file_name).as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif") {
                    if let Some((width, height)) = std::fs::read(&to).ok().and_then(|bytes| image_ops::size_of(&bytes).ok()) {
                        clash["width"] = json!(width);
                        clash["height"] = json!(height);
                    }
                    clash["preview"] = json!(format!("send/{token}/{}", preview_list.len()));
                    preview_list.push(to.clone());
                }
                item["clash"] = clash;
                item["bothPath"] = json!(common_system::file_name_free(&folder, &file_name).to_string_lossy());
                if meta.is_dir() {
                    item["problem"] = json!("a folder of that name is there");
                }
            }
            item_list.push(item);
        }
        inner.send_preview = Some((token, preview_list));
        let clash_count = item_list.iter().filter(|item| !item["clash"].is_null() && item.get("problem").is_none()).count();
        Ok(json!({ "folder": folder.to_string_lossy(), "mode": mode, "itemList": item_list, "clashCount": clash_count }))
    }

    /// A capture sent to a folder (doc/scap_core.md#sent-to-a-folder). Its file there: moved (the capture
    /// bound to it where it went) or copied (the capture stays bound to its own); a picture changed since
    /// it was saved is written there as it is seen now. No file: written there, and bound to it. A file
    /// of the same name there is replaced (into the Recycle Bin), kept beside (`_2`), or the capture is
    /// skipped, as `onClash` says; said nothing, it is refused. bytes: the picture as it is seen, when
    /// shapes are drawn over it and it is written.
    fn capture_send(&self, param: &Value, bytes: &[u8]) -> Result<Value> {
        let folder = Api::send_folder(param)?;
        let mode = if param_text(param, "mode") == "copy" { "copy" } else { "move" };
        let mut inner = self.lock();
        let id = param_need(param, "id")?;
        let mut capture = inner.session.capture(id)?.clone();
        let from = capture.saved.as_ref().map(|saved| PathBuf::from(&saved.path)).filter(|path| path.is_file());
        let is_image = capture.kind == "image";
        if !is_image && from.is_none() {
            return Err(not_found("the file of the recording is no longer there"));
        }
        let ext = image_format_of(&text_of(&inner.value_by_key(), "save.format")).unwrap_or("png");
        let file_name = match &from {
            Some(from) => from.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default(),
            None => format!("{}.{ext}", capture.name),
        };
        let mut to = folder.join(&file_name);
        if from.as_ref().is_some_and(|from| common_system::file_same(from, &to)) {
            return Err(conflict(format!("{} is in that folder already", file_name)));
        }
        // the picture as it is seen is written: never saved, or changed since
        let is_written = is_image && (from.is_none() || capture.is_dirty());
        if is_written && bytes.is_empty() && !capture.annotation_list.is_empty() {
            return Err(invalid("what is drawn over the image is written by the page handing the whole picture in"));
        }
        let mut is_replaced = false;
        if let Ok(meta) = std::fs::symlink_metadata(&to) {
            match param_text(param, "onClash") {
                "skip" => {
                    let mut answer = inner.answer(&capture.id);
                    answer["result"] = json!("skipped");
                    return Ok(answer);
                }
                "both" => to = common_system::file_name_free(&folder, &file_name),
                "replace" if meta.is_file() => is_replaced = true,
                "replace" => return Err(conflict(format!("a folder named {file_name} is there"))),
                _ => return Err(conflict(format!("{} is there already", to.display()))),
            }
        }
        let format = image_format_of(&ext_of(&to.to_string_lossy())).unwrap_or(ext);
        let result = match from {
            None => {
                if is_replaced {
                    crate::trash::file_trash(&to)?;
                }
                inner.picture_write(&capture, &to, format, bytes)?;
                inner.saved_set(&mut capture, &to);
                "saved"
            }
            Some(from) => {
                // the file moved or copied with the core free: a video onto a share takes a while
                drop(inner);
                if is_replaced {
                    crate::trash::file_trash(&to)?;
                }
                if mode == "move" {
                    common_system::file_move(&from, &to)?;
                } else if !is_written {
                    common_system::file_copy(&from, &to)?;
                }
                inner = self.lock();
                // read again: what changed of it meanwhile is kept
                capture = inner.session.capture(id)?.clone();
                if mode == "move" {
                    let (from_text, to_text) = (from.to_string_lossy().to_string(), to.to_string_lossy().to_string());
                    // the file it was opened from, the video it plays: where the file went
                    if capture.source["path"].as_str() == Some(from_text.as_str()) {
                        capture.source["path"] = json!(to_text);
                    }
                    if let Some(record) = capture.record.as_mut().filter(|record| record["path"].as_str() == Some(from_text.as_str())) {
                        record["path"] = json!(to_text);
                    }
                    if let Some(saved) = capture.saved.as_mut() {
                        saved.path = to_text;
                    }
                    // a picture changed since it was saved: the file there is the picture as it is seen
                    if is_written {
                        inner.picture_write(&capture, &to, format, bytes)?;
                        inner.saved_set(&mut capture, &to);
                    }
                    // its name is its file's (kept beside another: name_2)
                    capture.name = to.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or(capture.name);
                    "moved"
                } else {
                    if is_written {
                        inner.picture_write(&capture, &to, format, bytes)?;
                    }
                    "copied"
                }
            }
        };
        crate::folder::recent_touch(&mut inner.session.data.folder_recent_list, &folder.to_string_lossy());
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        inner_ref.session.write(&inner_ref.store)?;
        let mut answer = inner.answer(&capture.id);
        answer["result"] = json!(result);
        answer["path"] = json!(to.to_string_lossy());
        Ok(answer)
    }

    /// A capture renamed (doc/scap_core.md#renaming): its tab, and the file it is bound to with it, in
    /// the same folder, its extension kept. A name another file of that folder has is refused, never
    /// given `_2`: the person chose it. Its file not there (deleted, gone): a picture is written again
    /// under the new name by Save; a recording, whose file the app never writes, keeps saying where it was.
    fn capture_rename(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let id = param_need(param, "id")?;
        let mut capture = inner.session.capture(id)?.clone();
        let bound = capture.saved.as_ref().map(|saved| saved.path.clone()).or_else(|| capture.deleted.as_ref().map(|deleted| deleted.path.clone()));
        let ext = bound.as_deref().and_then(|path| Path::new(path).extension()).map(|ext| ext.to_string_lossy().to_string()).unwrap_or_default();
        let said = param_need(param, "name")?.trim();
        // its file's extension typed with the name is the extension, not a part of the name
        let said = said.len().checked_sub(ext.len() + 1).filter(|_| !ext.is_empty()).and_then(|at| said.get(at..).filter(|end| end.eq_ignore_ascii_case(&format!(".{ext}"))).map(|_| &said[..at])).unwrap_or(said);
        if said.trim().is_empty() {
            return Err(invalid("a name is not empty"));
        }
        let name = name_format::name_clean(said);
        let path_renamed = |path: &str| -> String {
            let path = Path::new(path);
            let file = if ext.is_empty() { name.clone() } else { format!("{name}.{ext}") };
            path.with_file_name(file).to_string_lossy().to_string()
        };
        let mut renamed_from = String::new();
        if let Some(saved) = capture.saved.as_mut() {
            let from = PathBuf::from(&saved.path);
            let to = path_renamed(&saved.path);
            if from.is_file() {
                if Path::new(&to) != from {
                    common_system::file_rename(&from, Path::new(&to))?;
                    renamed_from = saved.path.clone();
                }
                saved.path = to;
            } else if capture.kind == "image" {
                saved.path = to;
            }
        } else if let Some(deleted) = capture.deleted.as_mut().filter(|_| capture.kind == "image") {
            deleted.path = path_renamed(&deleted.path);
        }
        if !renamed_from.is_empty() {
            let path = capture.saved.as_ref().map(|saved| saved.path.clone()).unwrap_or_default();
            // the file it was opened from, the video it plays: the file renamed
            if capture.source["path"].as_str() == Some(renamed_from.as_str()) {
                capture.source["path"] = json!(path);
            }
            if let Some(record) = capture.record.as_mut().filter(|record| record["path"].as_str() == Some(renamed_from.as_str())) {
                record["path"] = json!(path);
            }
        }
        capture.name = name;
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture.clone())?;
        let mut answer = inner.answer(&capture.id);
        answer["isFileRenamed"] = json!(!renamed_from.is_empty());
        if !renamed_from.is_empty() {
            answer["path"] = capture.saved.as_ref().map(|saved| json!(saved.path)).unwrap_or(Value::Null);
        }
        Ok(answer)
    }

    /// The file a capture was saved to, deleted (into the Recycle Bin on Windows): the capture stays a tab,
    /// no longer saved, remembering where its file was. A picture keeps its image, and Save writes it there
    /// again; a recording is its file, of which the app keeps no copy: its tab says where the file was.
    fn capture_file_delete(&self, param: &Value) -> Result<Value> {
        let mut inner = self.lock();
        let id = param_need(param, "id")?;
        let mut capture = inner.session.capture(id)?.clone();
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

    /// The edit of a recording applied (doc/scap_impl.md#a-video-edited): the range kept, written over its
    /// file (`replace`: the old file into the Recycle Bin on Windows) or as a new file (`new`: `path`, else
    /// beside it, `{name}_cut`), which the recording is bound to from then on. The cut is made with the
    /// core free for other calls; the edit is cleared once it is applied.
    fn video_apply(&self, param: &Value) -> Result<Value> {
        let id = param_need(param, "id")?.to_string();
        let is_replace = match param_text(param, "mode") {
            "replace" => true,
            "new" => false,
            other => return Err(invalid(format!("an edit is saved over the file or as a new one (replace | new), not \"{other}\""))),
        };
        let capture = self.lock().session.capture(&id)?.clone();
        if capture.kind != "record" {
            return Err(invalid("a picture has no video to edit"));
        }
        let path = capture.saved.as_ref().map(|saved| PathBuf::from(&saved.path)).filter(|path| path.is_file()).ok_or_else(|| not_found("the video's file is not there"))?;
        let edit = capture.video_edit.clone().unwrap_or(Value::Null);
        let start_ms = edit["startMs"].as_u64().unwrap_or(0);
        let end_ms = match edit["endMs"].as_u64() {
            Some(end_ms) => end_ms,
            None => record::trim::video_info(&path)?["durationMs"].as_u64().ok_or_else(|| invalid("the edit keeps no range"))?,
        };
        // without encoding again unless the edit says otherwise (doc/scap_impl.md#a-video-edited)
        let key_frame_seconds = number_of(&self.lock().value_by_key(), "record.keyFrameSeconds");
        let option = record::trim::CutOption { is_lossless: edit["isLossless"].as_bool().unwrap_or(true), is_sound_removed: edit["isSoundRemoved"].as_bool().unwrap_or(false), key_frame_seconds };
        let ext = ext_of(&path.to_string_lossy());
        let stem = path.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_else(|| capture.name.clone());
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let target = if is_replace {
            dir.join(format!("{stem}.cutting.{ext}"))
        } else if !param_text(param, "path").is_empty() {
            PathBuf::from(param_text(param, "path"))
        } else {
            let mut target = dir.join(format!("{stem}_cut.{ext}"));
            let mut count = 1;
            while target.exists() {
                count += 1;
                target = dir.join(format!("{stem}_cut_{count}.{ext}"));
            }
            target
        };
        if target == path {
            return Err(invalid("a new file is another file than the video's"));
        }
        let done = record::trim::video_trim(&path, &target, start_ms, end_ms, option)?;
        let (final_path, is_recycled) = if is_replace {
            let is_recycled = match crate::trash::file_trash(&path) {
                Ok(is_recycled) => is_recycled,
                Err(error) => {
                    let _ = std::fs::remove_file(&target);
                    return Err(error);
                }
            };
            std::fs::rename(&target, &path).map_err(|error| external(format!("{} could not take the place of the video: {error}", target.display())))?;
            (path.clone(), is_recycled)
        } else {
            (target.clone(), false)
        };
        let mut inner = self.lock();
        let mut capture = inner.session.capture(&id)?.clone();
        let final_text = final_path.to_string_lossy().to_string();
        if let Some(record) = capture.record.as_mut() {
            record["path"] = json!(final_text);
            record["timeMs"] = done["timeMs"].clone();
            record["frameCount"] = done["frameCount"].clone();
            record["size"] = json!(std::fs::metadata(&final_path).map(|meta| meta.len()).unwrap_or(0));
        }
        if let Some(saved) = capture.saved.as_mut() {
            saved.path = final_text.clone();
            let value_by_key = inner.value_by_key();
            saved.time = name_format::time_text(&inner.zone(&value_by_key).at(Utc::now()));
        }
        if !is_replace {
            capture.name = final_path.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or(capture.name);
        }
        capture.video_edit = None;
        let inner_ref = &mut *inner;
        inner_ref.session.capture_write(&inner_ref.store, capture)?;
        let mut answer = inner.answer(&id);
        answer["path"] = json!(final_text);
        answer["isRecycled"] = json!(is_recycled);
        answer["video"] = done;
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
        let key_frame_seconds = number_of(&value_by_key, "record.keyFrameSeconds");
        let recorder = Recorder::start(RecordOption { rect, fps, with_pointer, format, path, bitrate_mbps: 0.0, key_frame_seconds })?;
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
            ["send", token, index] => {
                let path = inner.send_preview.as_ref().filter(|(held, _)| held == token).and_then(|(_, list)| list.get(index.parse::<usize>().ok()?)).cloned();
                drop(inner);
                let path = path.ok_or_else(|| not_found("that picture is no longer shown"))?;
                Ok(FileGot::Path(content_type_of(&ext_of(&path.to_string_lossy())).into(), path))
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
