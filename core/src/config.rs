//! What the app does, as a person set it (doc/scap_core.md#the-config): the keys the app declares, in the
//! form of react-doc's package app-config (`{ key, type, default, label, description, group }`). The
//! values are kept as config layers of a frontend object (store.rs); with nothing set, every key is
//! its default.

use serde_json::{Value, json};

pub const APP: &str = "screen-capture";

/// the delays offered beside none and one typed (`capture.delaySeconds`): the menus of the editor and of
/// the tray read them here
pub const DELAY_LIST: &[u32] = &[3, 5, 10];

/// the keys of the app, in the order a page lists them
pub fn declare_list() -> Vec<Value> {
    vec![
        json!({ "key": "save.dir", "type": "string", "default": "", "group": "save", "label": "Save folder", "description": "Where Save writes a capture, and where a recording is written. Empty: the Downloads folder of the account." }),
        json!({ "key": "save.nameFormat", "type": "string", "default": crate::name_format::FORMAT_DEFAULT, "group": "save", "label": "File name pattern",
                "description": "The name a capture is saved under, read at the time it was taken: ${date:YYYYMMDD_HHmmss} (YYYY MM DD HH mm ss SSS SS Z ZZ), ${zone} (+09), ${n} ${n:4}, ${width} ${height} ${mode}; the rest as it is." }),
        json!({ "key": "save.zone", "type": "string", "default": "local", "group": "save", "label": "Time zone of the name", "description": "local, UTC, a distance from UTC (+09:00) or the name of a zone (Asia/Tokyo)." }),
        json!({ "key": "save.format", "type": "enum", "default": "png", "valueList": ["png", "jpg"], "group": "save", "label": "Image format" }),
        json!({ "key": "save.jpgQuality", "type": "number", "default": 90, "min": 1, "max": 100, "group": "save", "label": "JPEG quality" }),
        json!({ "key": "save.isEditKept", "type": "boolean", "default": false, "group": "save", "label": "Keep the drawing editable in a saved PNG",
                "description": "A PNG saved then holds its shapes and the picture under them: opened again, here or on another machine, its shapes can still be moved, changed or removed. The file grows, and what a shape covers stays in it: leave this off for a picture whose covered parts must not be seen." }),
        json!({ "key": "save.isAskEachTime", "type": "boolean", "default": false, "group": "save", "label": "Ask where to save each time", "description": "Off: Save writes into the save folder under the formatted name at once." }),
        json!({ "key": "capture.delaySeconds", "type": "number", "default": 0, "min": 0, "max": 3600, "group": "capture", "label": "Seconds before a screenshot is taken",
                "description": "0: at once. Otherwise every screenshot, by a key, the tray or the editor, waits so long, with a countdown in the corner of the screen: time to open a menu or to hover over something. A recording does not wait." }),
        json!({ "key": "capture.isPointerIncluded", "type": "boolean", "default": false, "group": "capture", "label": "Include the pointer" }),
        json!({ "key": "capture.isWindowHidden", "type": "boolean", "default": true, "group": "capture", "label": "Hide the editor while capturing" }),
        json!({ "key": "capture.isWindowShown", "type": "boolean", "default": true, "group": "capture", "label": "Show the editor after a capture" }),
        json!({ "key": "capture.isCopied", "type": "boolean", "default": false, "group": "capture", "label": "Copy a capture to the clipboard at once" }),
        json!({ "key": "capture.isSavedAtOnce", "type": "boolean", "default": false, "group": "capture", "label": "Save a capture at once" }),
        json!({ "key": "record.format", "type": "enum", "default": "mp4", "valueList": ["mp4", "gif"], "group": "record", "label": "Video format" }),
        json!({ "key": "record.fps", "type": "number", "default": 15, "min": 1, "max": 60, "group": "record", "label": "Frames a second" }),
        json!({ "key": "record.keyFrameSeconds", "type": "number", "default": 1, "min": 1, "max": 60, "group": "record", "label": "Seconds between key frames (mp4)",
                "description": "A recording is cut without encoding it again at its key frames alone: the closer they are, the finer such a cut; the file grows a little." }),
        json!({ "key": "record.startMode", "type": "enum", "default": "instant", "valueList": ["instant", "ready"], "group": "record", "label": "When a recording starts",
                "description": "At once: as soon as the rectangle is chosen, for something brief. After adjusting: the rectangle stays on the screen to be moved and resized, and the recording starts with Start (a tutorial)." }),
        json!({ "key": "record.isPointerIncluded", "type": "boolean", "default": true, "group": "record", "label": "Include the pointer" }),
        json!({ "key": "edit.mode", "type": "enum", "default": "everyday", "valueList": ["everyday", "precise"], "group": "edit", "label": "Editing mode",
                "description": "Everyday: a press on a shape selects it whatever tool is in hand, and a drag moves it; a tool draws where nothing is drawn. Precise: a tool draws wherever it is pressed, and Select alone selects, as in a professional editor." }),
        json!({ "key": "edit.textResize", "type": "enum", "default": "wrap", "valueList": ["wrap", "scale"], "group": "edit", "label": "A text box resized",
                "description": "Lines broken: the letters keep their size, the width of the box decides where its lines break. Letters scaled: the letters grow and shrink with the box." }),
        json!({ "key": "tab.closedKeepCount", "type": "number", "default": 30, "min": 0, "max": 500, "group": "tab", "label": "Closed tabs kept", "description": "How many closed tabs can still be reopened; an older one is released (into the trashbin, when no file holds it)." }),
        json!({ "key": "trash.keepDays", "type": "number", "default": 30, "min": 1, "max": 3650, "group": "tab", "label": "Days the trashbin keeps a capture", "description": "A capture released while no file holds it waits in the trashbin so many days, then is removed for good. The trashbin can be emptied at any time." }),
        json!({ "key": "window.isCloseToTray", "type": "boolean", "default": true, "group": "window", "label": "Closing the window keeps the app in the tray", "description": "The keys of the whole system go on answering." }),
        json!({ "key": "app.language", "type": "enum", "default": "auto", "valueList": ["auto", "en", "ja", "zh"], "group": "window", "label": "Language" }),
    ]
}

pub fn text_of(value_by_key: &Value, key: &str) -> String {
    value_by_key.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

pub fn flag_of(value_by_key: &Value, key: &str) -> bool {
    value_by_key.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn number_of(value_by_key: &Value, key: &str) -> f64 {
    value_by_key.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}
