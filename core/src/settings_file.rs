//! A file of the settings (doc/scap_core.md#the-settings-file): what a person set, written out to be kept
//! or carried to another machine (`config/export`), and read back (`config/import`) by this version of
//! the app or by any later one.
//!
//! ```yaml
//! format: screen-capture.settings       # what the file is
//! formatVersion: 1                      # the shape of the file: a later app reads every earlier shape
//! app: { name: Screen Capture, version: 0.1.0 }
//! time: 2026-12-12T20:15:02.123+09:00   # when it was written, with its zone
//! setting:                              # the keys of the config a person set, nested as a config layer holds them
//!   save: { dir: 'D:\captures', format: jpg }
//! hotkey:                               # the keys of the keyboard a person changed: their own map, react-doc's grammar
//!   bindingList:
//!     - { key: alt+q, api: null }
//!     - { key: f1, api: capture/region, when: global }
//! ```
//!
//! What keeps an older file readable by a later app:
//!
//! - **Only what a person set is written**, never a default: a default a later version changes reaches
//!   whoever never set that key, after a restore too.
//! - **A value stands under the semantic key the app declares** (`save.dir`), nested as react-doc's
//!   config layers hold it, and a key of the keyboard in react-doc's grammar: names that outlive a
//!   version, read with the same checks as a value typed in the settings.
//! - **A key or a command renamed later is read under its new name** (`KEY_RENAME_LIST`,
//!   `COMMAND_RENAME_LIST`: a line added with the renaming, never taken out).
//! - **A shape of the file changed later gets a step of `upgrade`**, from one `formatVersion` to the
//!   next: an earlier file is lifted step by step to the shape this version reads.
//! - **What this version does not know is said and left out, never a failure**: a key no longer
//!   declared, a command that is none, a value its key does not take. A file of a later version is
//!   read for what this version knows, and says so.

use serde_json::{Map, Value, json};

use crate::error::{Result, invalid};

pub const FORMAT: &str = "screen-capture.settings";
pub const FORMAT_VERSION: u64 = 1;

/// keys of the config renamed since the first version: (the old key, the new key)
const KEY_RENAME_LIST: &[(&str, &str)] = &[];
/// commands renamed since the first version: (the old name, the new name)
const COMMAND_RENAME_LIST: &[(&str, &str)] = &[];

/// a file of the settings as this version reads it
#[derive(Debug, Clone)]
pub struct SettingsFile {
    /// the shape the file was written in
    pub format_version: u64,
    /// `{ name, version }` of the app that wrote it
    pub app: Value,
    pub time: String,
    /// the keys of the config it sets, dotted, in the order it says them
    pub setting_list: Vec<(String, Value)>,
    /// the bindings of the person's own keyboard map, as they are said (`{ key, api, when? }`)
    pub binding_list: Vec<Value>,
    /// what was read differently from how it is written: `{ kind: later | lifted, from, to, message }`
    /// (a later shape read in part, an older one lifted); kind and numbers for a page to say in its words
    pub note_list: Vec<Value>,
}

/// the document of a file: the keys of the config a person set (dotted, in their order) and the
/// bindings of their own map
pub fn document_make(setting_list: &[(String, Value)], binding_list: &[Value], app_version: &str, time: &str) -> Value {
    let mut setting = Map::new();
    for (key, value) in setting_list {
        nested_set(&mut setting, key, value.clone());
    }
    json!({
        "format": FORMAT,
        "formatVersion": FORMAT_VERSION,
        "app": { "name": crate::api::APP_NAME, "version": app_version },
        "time": time,
        "setting": setting,
        "hotkey": { "bindingList": binding_list },
    })
}

/// the text of a file: yaml, with what it is said in its first lines
pub fn document_text(document: &Value) -> Result<String> {
    let body = serde_yaml::to_string(document).map_err(|error| invalid(format!("the settings could not be written: {error}")))?;
    Ok(format!(
        "# The settings of Screen Capture: what a person set, over the defaults of the app.\n\
         # Read back by Settings > Import (this version or a later one). setting: the keys of the config;\n\
         # hotkey: the keys of the keyboard that differ from the default ones (react-doc's keyboard maps).\n{body}"
    ))
}

/// a file read: its shape checked, lifted to the shape of this version, its renamed names followed
pub fn document_read(text: &str) -> Result<SettingsFile> {
    let document: Value = serde_yaml::from_str(text).map_err(|error| invalid(format!("the file is not a file of settings: {error}")))?;
    if document.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(invalid(format!("the file is not a file of settings of {} (it says no format: {FORMAT})", crate::api::APP_NAME)));
    }
    let format_version = document.get("formatVersion").and_then(Value::as_u64).filter(|version| *version >= 1).ok_or_else(|| invalid("the file says no formatVersion"))?;
    let mut note_list = Vec::new();
    if format_version > FORMAT_VERSION {
        note_list.push(json!({ "kind": "later", "from": format_version, "to": FORMAT_VERSION,
            "message": format!("A later version of the app wrote this file (shape {format_version}; this version reads {FORMAT_VERSION}): what this version knows is taken.") }));
    }
    let document = upgrade(document, format_version, &mut note_list);

    let mut setting_list: Vec<(String, Value)> = Vec::new();
    if let Some(setting) = document.get("setting").and_then(Value::as_object) {
        leaf_list_of(setting, "", &mut setting_list);
    }
    for (key, value) in setting_list.iter_mut() {
        if let Some((_, renamed)) = KEY_RENAME_LIST.iter().find(|(old, _)| old == key) {
            *key = renamed.to_string();
        }
        // a file name format of the first versions (bare tokens) read in the syntax of ${…}
        if key == "save.nameFormat" {
            if let Some(upgraded) = value.as_str().and_then(crate::name_format::format_upgrade) {
                *value = json!(upgraded);
            }
        }
    }
    let mut binding_list: Vec<Value> = document.get("hotkey").and_then(|hotkey| hotkey.get("bindingList")).and_then(Value::as_array).cloned().unwrap_or_default();
    for binding in binding_list.iter_mut() {
        let renamed = binding.get("api").and_then(Value::as_str).and_then(|api| COMMAND_RENAME_LIST.iter().find(|(old, _)| *old == api)).map(|(_, new)| *new);
        if let (Some(renamed), Some(said)) = (renamed, binding.as_object_mut()) {
            said.insert("api".into(), json!(renamed));
        }
    }
    Ok(SettingsFile {
        format_version,
        app: document.get("app").cloned().unwrap_or(Value::Null),
        time: document.get("time").and_then(Value::as_str).unwrap_or("").to_string(),
        setting_list,
        binding_list,
        note_list,
    })
}

/// A file of an earlier shape lifted to the shape this version reads, one step a version: a shape
/// changed later adds its step here (`2 => …` lifting a file of shape 1 to shape 2), and says what it did.
fn upgrade(document: Value, from: u64, note_list: &mut Vec<Value>) -> Value {
    let mut version = from;
    let lifted = document;
    while version < FORMAT_VERSION {
        // no step yet: shape 1 is the first
        note_list.push(json!({ "kind": "lifted", "from": version, "to": version + 1, "message": format!("The file was lifted from shape {version} to {}.", version + 1) }));
        version += 1;
    }
    lifted
}

/// the leaves of a nested mapping, by their dotted keys: a mapping is a way to a key, anything else a value
fn leaf_list_of(map: &Map<String, Value>, prefix: &str, out: &mut Vec<(String, Value)>) {
    for (name, value) in map {
        let key = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
        match value {
            Value::Object(child) => leaf_list_of(child, &key, out),
            _ => out.push((key, value.clone())),
        }
    }
}

fn nested_set(map: &mut Map<String, Value>, dotted_key: &str, value: Value) {
    match dotted_key.split_once('.') {
        None => {
            map.insert(dotted_key.to_string(), value);
        }
        Some((head, rest)) => {
            let child = map.entry(head.to_string()).or_insert_with(|| Value::Object(Map::new()));
            if !child.is_object() {
                *child = Value::Object(Map::new());
            }
            if let Some(child) = child.as_object_mut() {
                nested_set(child, rest, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_written_is_read_back_as_it_was() {
        let setting_list = vec![("save.dir".to_string(), json!("D:\\captures")), ("save.format".to_string(), json!("jpg")), ("edit.mode".to_string(), json!("precise"))];
        let binding_list = vec![json!({ "key": "alt+q", "api": null }), json!({ "key": "f1", "api": "capture/region", "when": "global" })];
        let text = document_text(&document_make(&setting_list, &binding_list, "0.1.0", "2026-12-12T20:15:02.123+09:00")).unwrap();
        assert!(text.starts_with("# The settings of Screen Capture"));
        assert!(text.contains("setting:\n  save:\n    dir: D:\\captures\n    format: jpg\n"), "{text}");
        let read = document_read(&text).unwrap();
        assert_eq!(read.format_version, 1);
        assert_eq!(read.setting_list, setting_list);
        assert_eq!(read.binding_list, binding_list);
        assert_eq!(read.time, "2026-12-12T20:15:02.123+09:00");
        assert!(read.note_list.is_empty());
    }

    #[test]
    fn a_file_of_another_kind_is_refused_and_a_later_one_read_for_what_is_known() {
        assert!(document_read("hotkeyMap: { bindingList: [] }").is_err());
        assert!(document_read("format: screen-capture.settings\n").is_err());
        assert!(document_read("not: [yaml").is_err());
        // a later shape: read, and said; JSON is read as well, being yaml
        let later = document_read(r#"{ "format": "screen-capture.settings", "formatVersion": 7, "setting": { "save": { "format": "png" } }, "somethingNew": 1 }"#).unwrap();
        assert_eq!(later.setting_list, vec![("save.format".to_string(), json!("png"))]);
        assert_eq!(later.note_list.len(), 1);
        assert_eq!((later.note_list[0]["kind"].as_str(), later.note_list[0]["from"].as_u64()), (Some("later"), Some(7)));
    }
}
