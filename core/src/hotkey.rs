//! Keyboard maps (doc/scap_impl_hotkey.md), in react-doc's grammar and files
//! (@react-doc/main/doc_page_impl_api_hotkey.md): a key is modifiers and one key joined by `+`
//! (`ctrl+shift+t`), a chord two such strokes; a map is a yaml file of bindings `{ key, api, when? }`,
//! maps are stacked lowest first and a later binding of a key wins, `api: null` unbinding it.
//!
//! The page stacks the maps and resolves a key pressed in the window with react-doc's own module.
//! This side reads and writes the files, checks every key as that module does, and says which
//! bindings are **system-wide** (`when: global`): those the window registers with the system, so they
//! answer while another program has the focus.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

use crate::error::{Result, external, invalid};

pub const WHEN_GLOBAL: &str = "global";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stroke {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
    pub key: String,
}

impl Stroke {
    /// the canonical text: the modifiers in a fixed order, then the key
    pub fn text(&self) -> String {
        let mut part_list: Vec<&str> = Vec::new();
        if self.ctrl {
            part_list.push("ctrl");
        }
        if self.shift {
            part_list.push("shift");
        }
        if self.alt {
            part_list.push("alt");
        }
        if self.meta {
            part_list.push("meta");
        }
        part_list.push(&self.key);
        part_list.join("+")
    }

    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.alt || self.meta
    }
}

fn modifier_of(name: &str, is_mac: bool) -> Option<&'static str> {
    Some(match name {
        "ctrl" | "control" => "ctrl",
        "shift" => "shift",
        "alt" | "option" => "alt",
        "meta" | "cmd" | "command" | "win" | "super" => "meta",
        "mod" => {
            if is_mac {
                "meta"
            } else {
                "ctrl"
            }
        }
        _ => return None,
    })
}

const KEY_NAMED_LIST: [&str; 15] = ["escape", "enter", "space", "tab", "backspace", "delete", "insert", "up", "down", "left", "right", "home", "end", "pageup", "pagedown"];

fn key_name_normalize(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let alias = match lower.as_str() {
        "esc" => "escape",
        "return" => "enter",
        "spacebar" => "space",
        "del" => "delete",
        "ins" => "insert",
        "arrowup" => "up",
        "arrowdown" => "down",
        "arrowleft" => "left",
        "arrowright" => "right",
        "plus" => "+",
        "minus" => "-",
        _ => "",
    };
    if !alias.is_empty() {
        return Some(alias.to_string());
    }
    if KEY_NAMED_LIST.contains(&lower.as_str()) {
        return Some(lower);
    }
    if let Some(number) = lower.strip_prefix('f').and_then(|rest| rest.parse::<u32>().ok()) {
        if (1..=24).contains(&number) && lower == format!("f{number}") {
            return Some(lower);
        }
    }
    let mut chars = lower.chars();
    if let (Some(one), None) = (chars.next(), chars.next()) {
        if one.is_ascii_lowercase() || one.is_ascii_digit() || r"`-=[]\;',./+".contains(one) {
            return Some(lower);
        }
    }
    None
}

/// one stroke, as react-doc's `hotkeyStrokeParse` reads it
pub fn stroke_parse(text: &str, is_mac: bool) -> Result<Stroke> {
    let mut stroke = Stroke::default();
    let mut body = text.trim();
    let mut is_key_plus = false;
    if let Some(rest) = body.strip_suffix("++") {
        is_key_plus = true;
        body = rest;
    } else if body == "+" {
        is_key_plus = true;
        body = "";
    }
    let mut part_list: Vec<&str> = if body.is_empty() { Vec::new() } else { body.split('+').collect() };
    if is_key_plus {
        part_list.push("+");
    }
    if part_list.is_empty() {
        return Err(invalid(format!("\"{text}\": a key is missing")));
    }
    let last = part_list.len() - 1;
    for (index, part_raw) in part_list.iter().enumerate() {
        let part = part_raw.trim().to_lowercase();
        if part.is_empty() {
            return Err(invalid(if index == last { format!("\"{text}\": a key is missing") } else { format!("\"{text}\": empty part") }));
        }
        if index != last {
            let Some(modifier) = modifier_of(&part, is_mac) else { return Err(invalid(format!("\"{text}\": \"{}\" is not a modifier (ctrl, shift, alt, meta, mod)", part_raw.trim()))) };
            let slot = match modifier {
                "ctrl" => &mut stroke.ctrl,
                "shift" => &mut stroke.shift,
                "alt" => &mut stroke.alt,
                _ => &mut stroke.meta,
            };
            if *slot {
                return Err(invalid(format!("\"{text}\": {modifier} twice")));
            }
            *slot = true;
            continue;
        }
        stroke.key = key_name_normalize(&part).ok_or_else(|| invalid(format!("\"{text}\": unknown key \"{}\"", part_raw.trim())))?;
    }
    Ok(stroke)
}

/// a key text (one stroke, or a chord of two): its strokes and its canonical text
pub fn key_parse(text: &str, is_mac: bool) -> Result<(Vec<Stroke>, String)> {
    let stroke_text_list: Vec<&str> = text.split_whitespace().collect();
    if stroke_text_list.is_empty() {
        return Err(invalid("a key is empty"));
    }
    if stroke_text_list.len() > 2 {
        return Err(invalid(format!("\"{text}\": a chord has two strokes at most")));
    }
    let stroke_list = stroke_text_list.iter().map(|one| stroke_parse(one, is_mac)).collect::<Result<Vec<Stroke>>>()?;
    let canonical = stroke_list.iter().map(Stroke::text).collect::<Vec<String>>().join(" ");
    Ok((stroke_list, canonical))
}

pub fn platform_is_mac() -> bool {
    cfg!(target_os = "macos")
}

#[derive(Debug, Clone)]
pub struct Binding {
    /// the key as it is written in the file
    pub key: String,
    pub key_text: String,
    pub stroke_list: Vec<Stroke>,
    /// None: the key is unbound from the maps below
    pub api: Option<String>,
    pub params: Value,
    pub when: String,
    pub description: String,
}

impl Binding {
    pub fn view(&self) -> Value {
        let mut out = Map::new();
        out.insert("key".into(), json!(self.key_text));
        out.insert("api".into(), self.api.as_ref().map(|api| json!(api)).unwrap_or(Value::Null));
        if self.params.as_object().is_some_and(|params| !params.is_empty()) {
            out.insert("params".into(), self.params.clone());
        }
        if !self.when.is_empty() {
            out.insert("when".into(), json!(self.when));
        }
        if !self.description.is_empty() {
            out.insert("description".into(), json!(self.description));
        }
        Value::Object(out)
    }
}

#[derive(Debug, Clone, Default)]
pub struct KeyMap {
    pub id: String,
    pub source: String,
    pub description: String,
    pub binding_list: Vec<Binding>,
    /// what was left out of it, each said: `{ place, message }`
    pub problem_list: Vec<Value>,
}

impl KeyMap {
    pub fn view(&self) -> Value {
        json!({ "id": self.id, "source": self.source, "description": self.description,
                "bindingList": self.binding_list.iter().map(Binding::view).collect::<Vec<Value>>(), "problemList": self.problem_list })
    }
}

fn binding_of(raw: &Value, is_mac: bool) -> Result<Binding> {
    let Some(said) = raw.as_object() else { return Err(invalid("a binding is a mapping { key, api }")) };
    let key = match said.get("key") {
        Some(Value::String(key)) => key.clone(),
        Some(Value::Number(key)) => key.to_string(),
        _ => String::new(),
    };
    let (stroke_list, key_text) = key_parse(&key, is_mac)?;
    let api = match said.get("api") {
        Some(Value::Null) => None,
        Some(Value::String(api)) if !api.trim().is_empty() => Some(api.trim().to_string()),
        _ => return Err(invalid(format!("\"{key_text}\": a binding names an api, or api: null to unbind the key"))),
    };
    let params = match said.get("params") {
        None => json!({}),
        Some(Value::Object(params)) => Value::Object(params.clone()),
        Some(_) => return Err(invalid(format!("\"{key_text}\": params must be a mapping"))),
    };
    let text_of = |name: &str| said.get(name).and_then(Value::as_str).unwrap_or("").trim().to_string();
    Ok(Binding { key, key_text, stroke_list, api, params, when: text_of("when"), description: text_of("description") })
}

/// the bindings of a map as they are said (a list of `{ key, api, … }`): the valid ones, and what was
/// left out with why
pub fn binding_list_read(said: &Value, is_mac: bool) -> (Vec<Binding>, Vec<Value>) {
    let mut binding_list = Vec::new();
    let mut problem_list = Vec::new();
    for (index, raw) in said.as_array().into_iter().flatten().enumerate() {
        match binding_of(raw, is_mac) {
            Ok(binding) => binding_list.push(binding),
            Err(error) => problem_list.push(json!({ "place": format!("bindingList[{index}]"), "message": error.message })),
        }
    }
    (binding_list, problem_list)
}

/// a map said as text (yaml): `hotkeyMap: { id?, description?, bindingList }`; its includes are not
/// followed (`map_file_read` does)
pub fn map_text_read(text: &str, id: &str, source: &str, is_mac: bool) -> KeyMap {
    let mut map = KeyMap { id: id.to_string(), source: source.to_string(), ..KeyMap::default() };
    let parsed: Value = match serde_yaml::from_str::<Value>(text) {
        Ok(parsed) => parsed,
        Err(error) => {
            map.problem_list.push(json!({ "place": "", "message": format!("the map is no yaml: {error}") }));
            return map;
        }
    };
    let Some(said) = parsed.get("hotkeyMap") else {
        if !parsed.is_null() {
            map.problem_list.push(json!({ "place": "", "message": "a map file holds hotkeyMap: { bindingList }" }));
        }
        return map;
    };
    if let Some(said_id) = said.get("id").and_then(Value::as_str).filter(|said_id| !said_id.trim().is_empty()) {
        map.id = said_id.trim().to_string();
    }
    map.description = said.get("description").and_then(Value::as_str).unwrap_or("").to_string();
    let (binding_list, problem_list) = binding_list_read(said.get("bindingList").unwrap_or(&Value::Null), is_mac);
    map.binding_list = binding_list;
    map.problem_list = problem_list;
    map
}

/// a map file with what it includes (`include`: paths relative to it), the bindings of its includes
/// first; a file included twice is read once, a cycle is said and cut
pub fn map_file_read(file: &Path, is_mac: bool) -> KeyMap {
    let id = file.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_default();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = KeyMap { id, source: file.to_string_lossy().to_string(), ..KeyMap::default() };
    map_file_into(file, is_mac, &mut seen, &mut out, true);
    out
}

fn map_file_into(file: &Path, is_mac: bool, seen: &mut Vec<PathBuf>, out: &mut KeyMap, is_top: bool) {
    let key = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    let Ok(text) = std::fs::read_to_string(file) else {
        if !is_top {
            out.problem_list.push(json!({ "place": "include", "message": format!("{} is not found", file.display()) }));
        }
        return;
    };
    let include_list: Vec<String> = serde_yaml::from_str::<Value>(&text)
        .ok()
        .and_then(|parsed| parsed.get("hotkeyMap").and_then(|said| said.get("include")).and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|one| one.as_str().map(str::to_string))
        .collect();
    for include in include_list {
        map_file_into(&file.parent().unwrap_or(Path::new(".")).join(include), is_mac, seen, out, false);
    }
    let own = map_text_read(&text, &out.id, &file.to_string_lossy(), is_mac);
    if is_top {
        out.id = own.id;
        out.description = own.description;
    }
    out.binding_list.extend(own.binding_list);
    out.problem_list.extend(own.problem_list);
}

/// a map written as a file of the grammar
pub fn map_file_write(file: &Path, description: &str, binding_list: &[Binding]) -> Result<()> {
    let mut text = String::new();
    text.push_str("# The keys a person changed, over the default keys of the app (the map below this one).\n");
    text.push_str("# Written by the settings of the app; the grammar is react-doc's keyboard maps:\n");
    text.push_str("# a binding is { key, api, when? }; api: null unbinds a key; when: global is a key of the whole system.\n");
    let body = json!({ "hotkeyMap": { "description": description, "bindingList": binding_list.iter().map(Binding::view).collect::<Vec<Value>>() } });
    text.push_str(&serde_yaml::to_string(&body).map_err(|error| external(format!("the map could not be written: {error}")))?);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = file.with_extension("yaml.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, file)?;
    Ok(())
}

/// the bindings of the whole system the stack asks for now (maps lowest first): for every key, its
/// topmost binding, taken when it is `when: global` and names an api. One stroke only: the system
/// knows no chord
pub fn global_binding_list(map_list: &[KeyMap]) -> Vec<Binding> {
    let mut key_seen: Vec<String> = Vec::new();
    let mut out: Vec<Binding> = Vec::new();
    for map in map_list.iter().rev() {
        for binding in map.binding_list.iter().rev() {
            if key_seen.contains(&binding.key_text) {
                continue;
            }
            key_seen.push(binding.key_text.clone());
            if binding.when == WHEN_GLOBAL && binding.api.is_some() && binding.stroke_list.len() == 1 {
                out.push(binding.clone());
            }
        }
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_as_the_page_reads_it() {
        assert_eq!(key_parse("Alt+Q", false).unwrap().1, "alt+q");
        assert_eq!(key_parse("shift+ctrl+T", false).unwrap().1, "ctrl+shift+t");
        assert_eq!(key_parse("mod+,", false).unwrap().1, "ctrl+,");
        assert_eq!(key_parse("mod+,", true).unwrap().1, "meta+,");
        assert_eq!(key_parse("ctrl++", false).unwrap().1, "ctrl++");
        assert_eq!(key_parse("ctrl+k  ctrl+s", false).unwrap().1, "ctrl+k ctrl+s");
        assert_eq!(key_parse("cmd+del", false).unwrap().1, "meta+delete");
        assert_eq!(key_parse("f12", false).unwrap().1, "f12");
        for wrong in ["", "ctrl+", "ctrl+ctrl+a", "hyper+a", "f25", "ctrl+ab", "a b c"] {
            assert!(key_parse(wrong, false).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_topmost_binding_of_a_key_decides_whether_it_is_of_the_system() {
        let default = map_text_read("hotkeyMap:\n  bindingList:\n    - { key: alt+q, api: capture/region, when: global }\n    - { key: alt+w, api: capture/window, when: global }\n    - { key: ctrl+s, api: file/save }\n", "default", "", false);
        let own = map_text_read("hotkeyMap:\n  bindingList:\n    - { key: alt+w, api: null }\n    - { key: ctrl+alt+a, api: capture/window, when: global }\n    - { key: alt+q, api: capture/region }\n    - { key: nokey+1, api: x }\n", "main", "", false);
        assert_eq!(own.problem_list.len(), 1);
        let global: Vec<String> = global_binding_list(&[default.clone(), own]).iter().map(|binding| format!("{} {}", binding.key_text, binding.api.clone().unwrap())).collect();
        assert_eq!(global, vec!["ctrl+alt+a capture/window"]);
        assert_eq!(global_binding_list(&[default]).len(), 2);
    }
}
