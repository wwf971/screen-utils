//! The apis run whole against the stand-in screen (doc/scap_impl.md#tests): what a person does with the
//! app, by the apis the window calls, over a data folder of its own.

use scap::api::{Api, FileGot};
use serde_json::{Value, json};
use std::path::PathBuf;

fn data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("scap-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn ask(api: &Api, name: &str, param: Value) -> Value {
    let answer = api.call(name, &param);
    assert_eq!(answer["code"], json!(0), "{name}: {}", answer["message"]);
    answer["data"].clone()
}

fn refused(api: &Api, name: &str, param: Value) -> i64 {
    api.call(name, &param)["code"].as_i64().unwrap()
}

fn stand_in() -> bool {
    !scap::capture::is_real()
}

#[test]
fn captures_are_tabs_kept_closed_and_reopened() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("tabs");
    let api = Api::open(&dir).unwrap();
    assert_eq!(ask(&api, "session/get", json!({}))["tabList"].as_array().unwrap().len(), 0);
    ask(&api, "config/set", json!({ "key": "save.zone", "value": "+09:00" }));

    let first = ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 100, "y": 100, "width": 400, "height": 300 } }));
    let first_id = first["id"].as_str().unwrap().to_string();
    let tab = &first["session"]["tabList"][0];
    assert_eq!((tab["width"].as_u64(), tab["height"].as_u64()), (Some(400), Some(300)));
    assert_eq!(tab["isDirty"], json!(true));
    // the name is the time it was taken, in the zone set: 20261212_02252200+09
    let name = tab["name"].as_str().unwrap();
    assert!(name.len() == 20 && name.ends_with("+09") && name.as_bytes()[8] == b'_', "{name}");
    assert!(tab["time"].as_str().unwrap().ends_with("+09:00"));

    let second_id = ask(&api, "capture/take", json!({ "mode": "window" }))["id"].as_str().unwrap().to_string();
    let third = ask(&api, "capture/take", json!({ "mode": "repeat" }));
    let third_id = third["id"].as_str().unwrap().to_string();
    assert_eq!(third["session"]["tabList"].as_array().unwrap().len(), 3);
    assert_eq!(third["session"]["activeId"], json!(third_id));

    // the image of a tab is read by its place
    let version = third["session"]["tabList"][2]["imageVersion"].as_str().unwrap().to_string();
    match api.file_get(&format!("capture/{third_id}/{version}")).unwrap() {
        FileGot::Path(content_type, file) => {
            assert_eq!(content_type, "image/png");
            assert_eq!(scap::image_ops::size_of(&std::fs::read(file).unwrap()).unwrap(), (400, 300));
        }
        FileGot::Bytes(..) => panic!("an image is a file"),
    }

    // closed: gone from the tabs, the newest closed first, and reopened where it stood
    ask(&api, "tab/close", json!({ "id": second_id }));
    let closed = ask(&api, "tab/close", json!({ "id": first_id }));
    assert_eq!(closed["session"]["tabList"].as_array().unwrap().len(), 1);
    assert_eq!(closed["session"]["closedList"][0]["id"], json!(first_id));
    let reopened = ask(&api, "tab/restore", json!({}));
    assert_eq!(reopened["id"], json!(first_id));
    assert_eq!(reopened["session"]["tabList"][0]["id"], json!(first_id));
    assert_eq!(reopened["session"]["activeId"], json!(first_id));
    let reopened = ask(&api, "tab/restore", json!({}));
    assert_eq!(reopened["session"]["tabList"].as_array().unwrap().iter().map(|tab| tab["id"].as_str().unwrap()).collect::<Vec<_>>(), vec![first_id.as_str(), second_id.as_str(), third_id.as_str()]);
    assert_eq!(refused(&api, "tab/restore", json!({})), -2);

    // the session is there again when the app is opened again
    drop(api);
    let api = Api::open(&dir).unwrap();
    let session = ask(&api, "session/get", json!({}));
    assert_eq!(session["tabList"].as_array().unwrap().len(), 3);
    assert_eq!(session["number"], json!(3));

    // what falls off the end of the closed tabs is released: never saved, into the trash; emptied, gone
    ask(&api, "config/set", json!({ "key": "tab.closedKeepCount", "value": 1 }));
    ask(&api, "tab/closeAll", json!({}));
    let session = ask(&api, "session/get", json!({}));
    assert_eq!(session["closedList"].as_array().unwrap().len(), 1);
    assert_eq!(session["trashList"].as_array().unwrap().len(), 2);
    ask(&api, "trash/clear", json!({}));
    assert!(matches!(api.file_get(&format!("capture/{first_id}/head")), Err(_)) || matches!(api.file_get(&format!("capture/{second_id}/head")), Err(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_image_is_changed_undone_and_saved_under_its_name() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("image");
    let out = dir.join("out");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.dir", "value": out.to_string_lossy() }));
    ask(&api, "config/set", json!({ "key": "save.nameFormat", "value": "shot_${date:YYYYMMDD}_${n:3}_${width}x${height}" }));
    assert_eq!(refused(&api, "config/set", json!({ "key": "save.nameFormat", "value": "${date}${bad}" })), -1);
    assert_eq!(refused(&api, "config/set", json!({ "key": "save.zone", "value": "Mars/Base" })), -1);
    assert_eq!(refused(&api, "config/set", json!({ "key": "save.jpgQuality", "value": 500 })), -1);
    // the delay of a screenshot: none at first, those offered and any other of its range taken
    assert_eq!(ask(&api, "config/get", json!({}))["value"]["capture.delaySeconds"], json!(0));
    for seconds in ask(&api, "app/info", json!({}))["delayList"].as_array().unwrap().iter().chain([&json!(7)]) {
        assert_eq!(&ask(&api, "config/set", json!({ "key": "capture.delaySeconds", "value": seconds }))["value"]["capture.delaySeconds"], seconds);
    }
    for bad in [json!(-1), json!(3601), json!("5")] {
        assert_eq!(refused(&api, "config/set", json!({ "key": "capture.delaySeconds", "value": bad })), -1);
    }

    let taken = ask(&api, "capture/take", json!({ "mode": "screen" }));
    let id = taken["id"].as_str().unwrap().to_string();
    let before = taken["session"]["tabList"][0].clone();
    assert!(before["name"].as_str().unwrap().starts_with("shot_2") && before["name"].as_str().unwrap().ends_with("_001_1600x900"), "{}", before["name"]);

    let cropped = ask(&api, "capture/crop", json!({ "id": id, "rect": { "x": 10, "y": 20, "width": 300, "height": 200 }, "annotationList": [{ "id": "a", "kind": "rect", "x": 1, "y": 2, "w": 30, "h": 20, "color": "#e7000b", "width": 3 }] }));
    let tab = &cropped["session"]["tabList"][0];
    assert_eq!((tab["width"].as_u64(), tab["height"].as_u64()), (Some(300), Some(200)));
    assert_ne!(tab["imageVersion"], before["imageVersion"]);
    let resized = ask(&api, "capture/resize", json!({ "id": id, "width": 150, "height": 100 }));
    assert_eq!(resized["session"]["tabList"][0]["width"], json!(150));

    // what is drawn over the image is saved by the page handing the whole picture in
    assert_eq!(refused(&api, "capture/save", json!({ "id": id })), -1);
    // undone: the image it was, nothing drawn over it
    let undone = ask(&api, "capture/state/set", json!({ "id": id, "imageVersion": before["imageVersion"], "annotationList": [] }));
    let tab = &undone["session"]["tabList"][0];
    assert_eq!((tab["width"].as_u64(), tab["height"].as_u64(), tab["imageVersion"].as_str()), (Some(1600), Some(900), before["imageVersion"].as_str()));

    let saved = ask(&api, "capture/save", json!({ "id": id }));
    let path = PathBuf::from(saved["path"].as_str().unwrap());
    assert_eq!(path.parent().unwrap(), out);
    assert_eq!(path.extension().unwrap(), "png");
    assert_eq!(scap::image_ops::size_of(&std::fs::read(&path).unwrap()).unwrap(), (1600, 900));
    assert_eq!(saved["session"]["tabList"][0]["isDirty"], json!(false));
    // changed after: it holds something no file holds, and Save writes the same file again
    let changed = ask(&api, "capture/crop", json!({ "id": id, "rect": { "x": 0, "y": 0, "width": 100, "height": 100 } }));
    assert_eq!(changed["session"]["tabList"][0]["isDirty"], json!(true));
    assert_eq!(ask(&api, "capture/save", json!({ "id": id }))["path"], saved["path"]);
    // as a jpg: another file beside it, by the format asked
    let jpg = ask(&api, "capture/save", json!({ "id": id, "format": "jpg" }));
    assert!(jpg["path"].as_str().unwrap().ends_with(".jpg"));
    assert_eq!(scap::image_ops::size_of(&std::fs::read(jpg["path"].as_str().unwrap()).unwrap()).unwrap(), (100, 100));

    // an image handed in (pasted) is a tab; a file opened is that file
    let png = std::fs::read(&path).unwrap();
    let pasted = api.call_bytes("capture/add", &json!({ "mode": "paste" }), &png);
    assert_eq!(pasted["code"], json!(0), "{}", pasted["message"]);
    // the file a tab is saved to: that tab
    let shown = ask(&api, "capture/open", json!({ "path": jpg["path"] }));
    assert_eq!((shown["found"].as_str(), shown["id"].as_str()), (Some("tab"), Some(id.as_str())));
    let copy = out.join("copy.jpg");
    std::fs::copy(jpg["path"].as_str().unwrap(), &copy).unwrap();
    let opened = ask(&api, "capture/open", json!({ "path": copy.to_string_lossy() }));
    let tab = opened["session"]["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == opened["id"]).unwrap();
    assert_eq!((tab["isDirty"].as_bool(), tab["mode"].as_str()), (Some(false), Some("file")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_keys_are_maps_stacked_and_a_recording_is_a_tab() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("keys");
    let api = Api::open(&dir).unwrap();
    let hotkey = ask(&api, "hotkey/get", json!({}));
    assert_eq!(hotkey["mapList"][0]["id"], json!("default"));
    assert!(hotkey["mapList"][0]["problemList"].as_array().unwrap().is_empty(), "{}", hotkey["mapList"][0]["problemList"]);
    assert_eq!(api.hotkey_global_list().iter().map(|binding| binding.key_text.as_str()).collect::<Vec<_>>(), vec!["alt+q", "shift+alt+q", "shift+alt+w", "shift+alt+r"]);

    // alt+q given up for ctrl+alt+a; reopening a tab on another key
    ask(&api, "hotkey/set", json!({ "bindingList": [
        { "key": "alt+q", "api": null }, { "key": "ctrl+alt+a", "api": "capture/region", "when": "global" },
        { "key": "ctrl+shift+t", "api": null }, { "key": "alt+z", "api": "tab/restore" },
    ] }));
    let global: Vec<String> = api.hotkey_global_list().iter().map(|binding| format!("{} {}", binding.key_text, binding.api.clone().unwrap())).collect();
    assert!(global.contains(&"ctrl+alt+a capture/region".to_string()) && !global.iter().any(|one| one.starts_with("alt+q ")), "{global:?}");
    // what acts on the editor is no key of the whole system; an unknown command is refused
    assert_eq!(refused(&api, "hotkey/set", json!({ "bindingList": [{ "key": "alt+z", "api": "tab/restore", "when": "global" }] })), -1);
    assert_eq!(refused(&api, "hotkey/set", json!({ "bindingList": [{ "key": "alt+z", "api": "nothing/here" }] })), -1);
    assert_eq!(refused(&api, "hotkey/set", json!({ "bindingList": [{ "key": "alt+", "api": "tab/restore" }] })), -1);

    ask(&api, "config/set", json!({ "key": "save.dir", "value": dir.join("out").to_string_lossy() }));
    ask(&api, "config/set", json!({ "key": "record.format", "value": "gif" }));
    let started = ask(&api, "record/start", json!({ "rect": { "x": 0, "y": 760, "width": 200, "height": 100 }, "fps": 20 }));
    assert_eq!(started["format"], json!("gif"));
    assert_eq!(refused(&api, "record/start", json!({ "rect": { "x": 0, "y": 0, "width": 100, "height": 100 } })), -3);
    std::thread::sleep(std::time::Duration::from_millis(350));
    let done = ask(&api, "record/stop", json!({}));
    let tab = &done["session"]["tabList"][0];
    assert_eq!((tab["kind"].as_str(), tab["isDirty"].as_bool()), (Some("record"), Some(false)));
    assert!(std::path::Path::new(tab["record"]["path"].as_str().unwrap()).is_file());
    assert!(matches!(api.file_get(&format!("record/{}", done["id"].as_str().unwrap())).unwrap(), FileGot::Path(content_type, _) if content_type == "image/gif"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_settings_are_exported_and_imported_back() {
    let dir = data_dir("settings");
    let api = Api::open(&dir).unwrap();
    // nothing set: the save folder is the Downloads folder of the account
    let plan = ask(&api, "config/export/plan", json!({}));
    let planned = plan["path"].as_str().unwrap();
    assert!(planned.contains("ScreenCapture-settings_") && planned.ends_with(".yaml"), "{planned}");
    if let Some(downloads) = dirs::download_dir() {
        assert!(PathBuf::from(planned).starts_with(downloads), "{planned}");
    }
    // nothing set: a file holding nothing
    let empty = ask(&api, "config/export", json!({}));
    assert_eq!((empty["settingCount"].as_u64(), empty["keyCount"].as_u64()), (Some(0), Some(0)));

    ask(&api, "config/set", json!({ "key": "save.format", "value": "jpg" }));
    ask(&api, "config/set", json!({ "key": "edit.mode", "value": "precise" }));
    let binding_list = json!([{ "key": "alt+q", "api": null }, { "key": "f9", "api": "capture/region", "when": "global" }]);
    ask(&api, "hotkey/set", json!({ "bindingList": binding_list }));
    let file = dir.join("out").join("settings.yaml");
    let written = ask(&api, "config/export", json!({ "path": file.to_string_lossy() }));
    assert_eq!((written["settingCount"].as_u64(), written["keyCount"].as_u64()), (Some(2), Some(2)));
    let text = std::fs::read_to_string(&file).unwrap();
    // only what was set: never a default
    assert!(text.contains("format: screen-capture.settings") && text.contains("formatVersion: 1") && text.contains("format: jpg") && text.contains("mode: precise"), "{text}");
    assert!(!text.contains("nameFormat"), "{text}");

    // another machine: other settings, then the file read and taken whole (a restore)
    let other = Api::open(&data_dir("settings-other")).unwrap();
    ask(&other, "config/set", json!({ "key": "save.format", "value": "png" }));
    ask(&other, "config/set", json!({ "key": "capture.isCopied", "value": true }));
    let read = ask(&other, "config/import/read", json!({ "path": file.to_string_lossy() }));
    let status_of = |key: &str| read["entryList"].as_array().unwrap().iter().find(|entry| entry["key"] == json!(key)).map(|entry| entry["status"].as_str().unwrap().to_string());
    assert_eq!(status_of("save.format").as_deref(), Some("change"));
    assert_eq!(status_of("edit.mode").as_deref(), Some("change"));
    assert_eq!(status_of("capture.isCopied").as_deref(), Some("reset"));
    assert_eq!(status_of("f9").as_deref(), Some("change"));
    let merged = ask(&other, "config/import", json!({ "path": file.to_string_lossy(), "mode": "merge" }));
    assert_eq!(merged["config"]["value"]["save.format"], json!("jpg"));
    assert_eq!(merged["config"]["value"]["capture.isCopied"], json!(true), "a merge keeps what the file does not set");
    let restored = ask(&other, "config/import", json!({ "path": file.to_string_lossy(), "mode": "replace" }));
    assert_eq!(restored["config"]["value"]["capture.isCopied"], json!(false), "a restore puts back the default of what the file does not set");
    assert_eq!(restored["config"]["value"]["edit.mode"], json!("precise"));
    let own = &restored["hotkey"]["mapList"][1]["bindingList"];
    assert_eq!(own.as_array().unwrap().len(), 2, "{own}");

    // a file of an older or a later version: what is not known is left out and said, the rest taken
    let later = dir.join("later.yaml");
    std::fs::write(&later, "format: screen-capture.settings\nformatVersion: 3\nsetting:\n  save: { format: png, somethingNew: 1 }\n  record: { fps: 900 }\nhotkey:\n  bindingList:\n    - { key: f8, api: capture/nothing }\n    - { key: f7, api: edit/copy, when: global }\n").unwrap();
    let read = ask(&other, "config/import/read", json!({ "path": later.to_string_lossy() }));
    assert_eq!(read["noteList"].as_array().unwrap().len(), 1);
    let status_list: Vec<(String, String)> = read["entryList"].as_array().unwrap().iter().filter(|entry| entry["status"] != json!("reset")).map(|entry| (entry["key"].as_str().unwrap().to_string(), entry["status"].as_str().unwrap().to_string())).collect();
    assert_eq!(status_list, vec![
        ("save.format".to_string(), "change".to_string()),
        ("save.somethingNew".to_string(), "unknown".to_string()),
        ("record.fps".to_string(), "invalid".to_string()),
        ("f8".to_string(), "unknown".to_string()),
        ("f7".to_string(), "invalid".to_string()),
    ]);
    let taken = ask(&other, "config/import", json!({ "path": later.to_string_lossy(), "mode": "merge" }));
    assert_eq!(taken["leftCount"].as_u64(), Some(4));
    assert_eq!(taken["config"]["value"]["save.format"], json!("png"));
    assert_eq!(taken["config"]["value"]["record.fps"], json!(15));

    // not a file of the settings: refused, nothing changed
    let wrong = dir.join("wrong.yaml");
    std::fs::write(&wrong, "hotkeyMap: { bindingList: [] }\n").unwrap();
    assert_eq!(refused(&other, "config/import", json!({ "path": wrong.to_string_lossy() })), -1);
}

#[test]
fn the_file_of_a_capture_is_deleted_and_the_capture_stays() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("delete");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.dir", "value": dir.join("saved").to_string_lossy() }));
    let id = ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 0, "y": 0, "width": 200, "height": 100 } }))["id"].as_str().unwrap().to_string();
    // not saved yet: nothing to delete
    assert_eq!(refused(&api, "capture/file/delete", json!({ "id": id })), -3);
    let saved = ask(&api, "capture/save", json!({ "id": id }));
    let path = PathBuf::from(saved["path"].as_str().unwrap());
    let tab = &saved["session"]["tabList"][0];
    assert!(path.is_file());
    assert_eq!((tab["isFileFound"].clone(), tab["isDirty"].clone()), (json!(true), json!(false)));

    // deleted: the file is gone (on the stand-in platforms removed; on Windows into the Recycle Bin), the
    // capture stays a tab, no longer saved, remembering where its file was, and not marked as unsaved
    let deleted = ask(&api, "capture/file/delete", json!({ "id": id }));
    assert!(!path.exists());
    assert_eq!(deleted["path"], json!(path.to_string_lossy()));
    let tab = &deleted["session"]["tabList"][0];
    assert_eq!(tab["id"], json!(id));
    assert!(tab["saved"].is_null());
    assert_eq!(tab["deleted"]["path"], json!(path.to_string_lossy()));
    // its file gone, it holds what no file holds: unsaved
    assert_eq!((tab["isFileFound"].clone(), tab["isDirty"].clone()), (json!(false), json!(true)));
    assert_eq!(refused(&api, "capture/file/delete", json!({ "id": id })), -3);

    // Save writes it again where it was
    assert_eq!(ask(&api, "capture/save/plan", json!({ "id": id }))["path"], json!(path.to_string_lossy()));
    let again = ask(&api, "capture/save", json!({ "id": id }));
    assert!(path.is_file());
    assert!(again["session"]["tabList"][0]["deleted"].is_null());

    // a file taken away outside the app: said, and unsaved
    std::fs::remove_file(&path).unwrap();
    let gone = ask(&api, "session/get", json!({}));
    assert_eq!((gone["tabList"][0]["isFileFound"].clone(), gone["tabList"][0]["isDirty"].clone()), (json!(false), json!(true)));
    assert_eq!(refused(&api, "capture/file/delete", json!({ "id": id })), -2);
    // forgotten: bound to no file, the file left as it is
    ask(&api, "capture/save", json!({ "id": id }));
    let forgotten = ask(&api, "capture/forget", json!({ "id": id }));
    assert!(forgotten["session"]["tabList"][0]["saved"].is_null() && path.is_file());
    assert_eq!(forgotten["session"]["tabList"][0]["isDirty"], json!(true));
    assert_eq!(refused(&api, "capture/forget", json!({ "id": id })), -3);

    // a recording moved while it records: the same size, another place, kept on the desktop
    ask(&api, "config/set", json!({ "key": "record.format", "value": "gif" }));
    ask(&api, "record/start", json!({ "rect": { "x": 0, "y": 600, "width": 160, "height": 80 }, "fps": 20 }));
    std::thread::sleep(std::time::Duration::from_millis(150));
    let moved = ask(&api, "record/move", json!({ "x": 300, "y": 640 }));
    assert_eq!(moved["rect"], json!({ "x": 300, "y": 640, "width": 160, "height": 80 }));
    let kept = ask(&api, "record/move", json!({ "x": -5000, "y": 100000 }));
    assert_eq!((kept["rect"]["x"].as_i64(), kept["rect"]["width"].as_u64()), (Some(0), Some(160)));
    std::thread::sleep(std::time::Duration::from_millis(150));
    let stopped = ask(&api, "record/stop", json!({}));
    assert!(stopped["session"]["tabList"].as_array().unwrap().iter().any(|tab| tab["kind"] == json!("record")));
    assert_eq!(refused(&api, "record/move", json!({ "x": 0, "y": 0 })), -3);

    // a recording's file too: the tab stays, saying where its file was
    ask(&api, "record/start", json!({ "rect": { "x": 0, "y": 700, "width": 160, "height": 80 }, "fps": 20 }));
    std::thread::sleep(std::time::Duration::from_millis(250));
    let recorded = ask(&api, "record/stop", json!({}));
    let record_id = recorded["id"].as_str().unwrap().to_string();
    let video = PathBuf::from(recorded["session"]["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == json!(record_id)).unwrap()["saved"]["path"].as_str().unwrap());
    assert!(video.is_file());
    let deleted = ask(&api, "capture/file/delete", json!({ "id": record_id }));
    assert!(!video.exists());
    let tab = deleted["session"]["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == json!(record_id)).unwrap().clone();
    assert_eq!((tab["isFileFound"].clone(), tab["deleted"]["path"].clone()), (json!(false), json!(video.to_string_lossy())));
}

#[test]
fn a_capture_released_is_gone_when_a_file_holds_it_else_in_the_trash() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("release");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.dir", "value": dir.join("saved").to_string_lossy() }));
    let take = || ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 0, "y": 0, "width": 120, "height": 90 } }))["id"].as_str().unwrap().to_string();
    let (saved_id, unsaved_id, changed_id) = (take(), take(), take());
    ask(&api, "capture/save", json!({ "id": saved_id }));
    ask(&api, "capture/save", json!({ "id": changed_id }));
    ask(&api, "capture/state/set", json!({ "id": changed_id, "annotationList": [{ "id": "a", "kind": "rect", "x": 1, "y": 2, "w": 30, "h": 20, "color": "#e7000b", "width": 3 }] }));

    let released = ask(&api, "tab/release", json!({ "idList": [saved_id, unsaved_id, changed_id] }));
    let to_of = |id: &str| released["releasedList"].as_array().unwrap().iter().find(|one| one["id"] == json!(id)).unwrap()["to"].as_str().unwrap().to_string();
    // saved and unchanged: its file holds it; never saved, or changed since: into the trash
    assert_eq!((to_of(&saved_id).as_str(), to_of(&unsaved_id).as_str(), to_of(&changed_id).as_str()), ("gone", "trash", "trash"));
    assert_eq!(released["session"]["tabList"].as_array().unwrap().len(), 0);
    let trash: Vec<String> = released["session"]["trashList"].as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(trash, vec![changed_id.clone(), unsaved_id.clone()]);
    // the trash outlives a restart; restored, a capture is a tab again with its image
    drop(api);
    let api = Api::open(&dir).unwrap();
    let restored = ask(&api, "trash/restore", json!({ "id": unsaved_id }));
    assert_eq!(restored["session"]["activeId"], json!(unsaved_id));
    assert_eq!(restored["session"]["trashList"].as_array().unwrap().len(), 1);
    assert!(matches!(api.file_get(&format!("capture/{unsaved_id}/head")), Ok(FileGot::Path(..))));
    // a closed tab falling off the closed tabs goes by the same rule
    ask(&api, "config/set", json!({ "key": "tab.closedKeepCount", "value": 0 }));
    let closed = ask(&api, "tab/close", json!({ "id": unsaved_id }));
    assert_eq!(closed["session"]["closedList"].as_array().unwrap().len(), 0);
    assert_eq!(closed["session"]["trashList"].as_array().unwrap().len(), 2);
    // emptied: gone for good
    assert_eq!(ask(&api, "trash/clear", json!({}))["count"].as_u64(), Some(2));
    assert_eq!(ask(&api, "session/get", json!({}))["trashList"].as_array().unwrap().len(), 0);
}

#[test]
fn a_recording_is_edited_kept_cut_and_forgotten() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("video");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.dir", "value": dir.join("saved").to_string_lossy() }));
    ask(&api, "config/set", json!({ "key": "record.format", "value": "gif" }));
    ask(&api, "record/start", json!({ "rect": { "x": 0, "y": 700, "width": 120, "height": 60 }, "fps": 20 }));
    std::thread::sleep(std::time::Duration::from_millis(900));
    let id = ask(&api, "record/stop", json!({}))["id"].as_str().unwrap().to_string();
    let info = ask(&api, "capture/video/info", json!({ "id": id }));
    assert_eq!(info["hasSound"], json!(false));
    // the edit is kept, across a restart; this one to the frame, encoded again
    ask(&api, "capture/videoEdit/set", json!({ "id": id, "edit": { "startMs": 100, "endMs": 400, "isLossless": false } }));
    drop(api);
    let api = Api::open(&dir).unwrap();
    let tab_of = |session: &Value| session["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == json!(id)).cloned().unwrap();
    assert_eq!(tab_of(&ask(&api, "session/get", json!({})))["videoEdit"], json!({ "startMs": 100, "endMs": 400, "isLossless": false }));
    // as a new file: bound to it, the old one left, the edit cleared
    let old = PathBuf::from(tab_of(&ask(&api, "session/get", json!({})))["saved"]["path"].as_str().unwrap());
    let cut = ask(&api, "capture/video/apply", json!({ "id": id, "mode": "new" }));
    let new = PathBuf::from(cut["path"].as_str().unwrap());
    assert!(old.is_file() && new.is_file() && new != old && new.to_string_lossy().contains("_cut"));
    let tab = tab_of(&cut["session"]);
    assert!(tab["videoEdit"].is_null());
    assert_eq!(tab["record"]["path"], json!(new.to_string_lossy()));
    assert!((250..=350).contains(&tab["record"]["timeMs"].as_u64().unwrap()), "{tab}");
    // over the same file, without encoding (the default): from border to border, a frame of a gif each
    let border_list = ask(&api, "capture/video/info", json!({ "id": id }))["borderList"].clone();
    ask(&api, "capture/videoEdit/set", json!({ "id": id, "edit": { "startMs": 0, "endMs": 150 } }));
    let over = ask(&api, "capture/video/apply", json!({ "id": id, "mode": "replace" }));
    assert_eq!(over["path"], json!(new.to_string_lossy()));
    assert!(new.is_file() && !dir.join("saved").read_dir().unwrap().any(|entry| entry.unwrap().file_name().to_string_lossy().contains(".cutting.")));
    let end_ms = over["video"]["endMs"].as_u64().unwrap();
    assert!(over["video"]["isLossless"] == json!(true) && end_ms >= 150 && border_list.as_array().unwrap().contains(&json!(end_ms)), "{} {border_list}", over["video"]);
    assert_eq!(tab_of(&over["session"])["record"]["timeMs"].as_u64().unwrap(), end_ms);
    // forgotten: out of the app, with its edit; its file left
    ask(&api, "capture/videoEdit/set", json!({ "id": id, "edit": { "startMs": 0, "endMs": 100 } }));
    let forgotten = ask(&api, "capture/forget", json!({ "id": id }));
    assert_eq!(forgotten["isRemoved"], json!(true));
    assert!(!forgotten["session"]["tabList"].as_array().unwrap().iter().any(|tab| tab["id"] == json!(id)));
    assert!(new.is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_dropped_or_opened_shows_its_tab_and_a_broken_one_makes_none() {
    let dir = data_dir("open");
    std::fs::create_dir_all(&dir).unwrap();
    let api = Api::open(&dir).unwrap();
    let frame = scap::capture::Frame::from_rgba(6, 4, [90, 90, 90, 255].repeat(6 * 4));
    let file = dir.join("picture.png");
    std::fs::write(&file, scap::image_ops::png_encode(&frame, false).unwrap()).unwrap();
    let path = file.to_string_lossy().to_string();
    let opened = ask(&api, "capture/open", json!({ "path": path }));
    let id = opened["id"].as_str().unwrap().to_string();
    assert_eq!(opened["found"], json!(""));
    assert_eq!(opened["session"]["tabList"].as_array().unwrap().len(), 1);
    // open again: the same tab, shown; closed, it is reopened
    ask(&api, "capture/take", json!({ "mode": "screen" }));
    let again = ask(&api, "capture/open", json!({ "path": path }));
    assert_eq!((again["found"].as_str(), again["id"].as_str(), again["session"]["activeId"].as_str()), (Some("tab"), Some(id.as_str()), Some(id.as_str())));
    assert_eq!(again["session"]["tabList"].as_array().unwrap().len(), 2);
    ask(&api, "tab/close", json!({ "id": id }));
    let reopened = ask(&api, "capture/open", json!({ "path": path }));
    assert_eq!((reopened["found"].as_str(), reopened["session"]["tabList"].as_array().unwrap().len()), (Some("closed"), 2));
    // what is no picture, or a broken one: refused, no tab
    let text = dir.join("notes.txt");
    std::fs::write(&text, "not a picture").unwrap();
    let broken = dir.join("broken.png");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.truncate(40);
    std::fs::write(&broken, bytes).unwrap();
    for bad in [&text, &broken, &dir.join("missing.png")] {
        assert_ne!(refused(&api, "capture/open", json!({ "path": bad.to_string_lossy() })), 0);
    }
    assert_eq!(ask(&api, "session/get", json!({}))["tabList"].as_array().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_drawing_kept_in_its_png_is_edited_again_once_the_capture_is_forgotten() {
    let dir = data_dir("edit-file");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.dir", "value": dir.join("saved").to_string_lossy() }));
    ask(&api, "config/set", json!({ "key": "save.isEditKept", "value": true }));
    let base = scap::capture::Frame::from_rgba(8, 6, [40, 40, 40, 255].repeat(8 * 6));
    let id = api.call_bytes("capture/add", &json!({ "mode": "paste" }), &scap::image_ops::png_encode(&base, true).unwrap())["data"]["id"].as_str().unwrap().to_string();
    let shape = json!({ "id": "s1", "kind": "rect", "x": 1, "y": 1, "w": 4, "h": 3, "color": "#e7000b", "width": 1 });
    ask(&api, "capture/state/set", json!({ "id": id, "annotationList": [shape] }));
    // the page hands in the picture with the shapes drawn into it
    let picture = scap::capture::Frame::from_rgba(8, 6, [200, 200, 200, 255].repeat(8 * 6));
    let saved = api.call_bytes("capture/save", &json!({ "id": id }), &scap::image_ops::png_encode(&picture, false).unwrap());
    assert_eq!(saved["code"], json!(0), "{}", saved["message"]);
    assert_eq!(saved["data"]["isEditKept"], json!(true));
    let path = saved["data"]["path"].as_str().unwrap().to_string();
    // forgotten and released: the app knows nothing of it
    ask(&api, "capture/forget", json!({ "id": id }));
    ask(&api, "tab/release", json!({ "id": id }));
    let opened = ask(&api, "capture/open", json!({ "path": path }));
    assert_eq!(opened["isEditRestored"], json!(true));
    let tab = opened["session"]["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == opened["id"]).cloned().unwrap();
    assert_eq!(tab["annotationList"], json!([shape]));
    assert_eq!(tab["isDirty"], json!(false));
    assert_eq!(tab["saved"]["path"], json!(path));
    // the image is the picture under the shapes, not the one saved
    let version = tab["imageVersion"].as_str().unwrap();
    let FileGot::Path(_, file) = api.file_get(&format!("capture/{}/{version}", tab["id"].as_str().unwrap())).unwrap() else { panic!() };
    assert_eq!(scap::image_ops::decode(&std::fs::read(file).unwrap()).unwrap().bgra, base.bgra);
    // changed by another program (its pixels): opened as a plain picture, saying why
    let changed = dir.join("changed.png");
    let document = scap::edit_file::edit_of_png(&std::fs::read(&path).unwrap()).unwrap().unwrap();
    let other = scap::capture::Frame::from_rgba(8, 6, [120, 120, 120, 255].repeat(8 * 6));
    std::fs::write(&changed, scap::edit_file::png_with_edit(&scap::image_ops::png_encode(&other, false).unwrap(), &document).unwrap()).unwrap();
    let plain = ask(&api, "capture/open", json!({ "path": changed.to_string_lossy() }));
    assert_eq!((plain["isEditRestored"].as_bool(), plain["editWhyNot"].as_str()), (None, Some("changed")));
    // off: a PNG holds no drawing
    ask(&api, "config/set", json!({ "key": "save.isEditKept", "value": false }));
    let plain_id = opened["id"].as_str().unwrap();
    let bare = dir.join("bare.png");
    ask(&api, "capture/state/set", json!({ "id": plain_id, "annotationList": [shape] }));
    let written = api.call_bytes("capture/save", &json!({ "id": plain_id, "path": bare.to_string_lossy() }), &scap::image_ops::png_encode(&picture, false).unwrap());
    assert_eq!(written["data"]["isEditKept"], json!(false));
    assert!(scap::edit_file::edit_of_png(&std::fs::read(&bare).unwrap()).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_name_format_of_the_first_versions_is_read_in_the_new_syntax() {
    let dir = data_dir("name-pattern");
    let api = Api::open(&dir).unwrap();
    ask(&api, "config/set", json!({ "key": "save.nameFormat", "value": "[shot]_YYYYmmdd_{n:3}" }));
    drop(api);
    let api = Api::open(&dir).unwrap();
    assert_eq!(ask(&api, "config/get", json!({}))["value"]["save.nameFormat"], json!("shot_${date:YYYYMMDD}_${n:3}"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_capture_renamed_renames_its_file_and_never_another() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("rename");
    let api = Api::open(&dir).unwrap();
    let saved_dir = dir.join("saved");
    ask(&api, "config/set", json!({ "key": "save.dir", "value": saved_dir.to_string_lossy() }));
    let take = || ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 0, "y": 0, "width": 120, "height": 90 } }))["id"].as_str().unwrap().to_string();
    let tab_of = |answer: &Value, id: &str| answer["session"]["tabList"].as_array().unwrap().iter().find(|tab| tab["id"] == json!(id)).unwrap().clone();

    // never saved: the tab alone is renamed, and Save writes the new name
    let id = take();
    let renamed = ask(&api, "capture/name/set", json!({ "id": id, "name": "  the login page  " }));
    assert_eq!((tab_of(&renamed, &id)["name"].clone(), renamed["isFileRenamed"].clone()), (json!("the login page"), json!(false)));
    assert_eq!(ask(&api, "capture/save/plan", json!({ "id": id }))["path"], json!(saved_dir.join("the login page.png").to_string_lossy()));

    // saved: its file is renamed with it, in its folder, its extension kept (typed with it or not), still saved
    let saved = PathBuf::from(ask(&api, "capture/save", json!({ "id": id }))["path"].as_str().unwrap());
    let renamed = ask(&api, "capture/name/set", json!({ "id": id, "name": "login: error.PNG" }));
    let path = saved_dir.join("login_ error.png");
    assert!(!saved.exists() && path.is_file());
    let tab = tab_of(&renamed, &id);
    assert_eq!((tab["name"].clone(), tab["saved"]["path"].clone(), renamed["isFileRenamed"].clone()), (json!("login_ error"), json!(path.to_string_lossy()), json!(true)));
    assert_eq!((tab["isFileFound"].clone(), tab["isDirty"].clone()), (json!(true), json!(false)));

    // a name another file has is refused, and neither file is touched; an empty one too
    let other_id = take();
    let other = PathBuf::from(ask(&api, "capture/save", json!({ "id": other_id }))["path"].as_str().unwrap());
    let other_name = other.file_stem().unwrap().to_string_lossy().to_string();
    assert_eq!(refused(&api, "capture/name/set", json!({ "id": id, "name": other_name })), -3);
    assert!(path.is_file() && other.is_file());
    assert_eq!(tab_of(&json!({ "session": ask(&api, "session/get", json!({})) }), &id)["name"], json!("login_ error"));
    assert_eq!(refused(&api, "capture/name/set", json!({ "id": id, "name": " .png " })), -1);

    // its file deleted: Save writes it again under the new name
    ask(&api, "capture/file/delete", json!({ "id": id }));
    ask(&api, "capture/name/set", json!({ "id": id, "name": "again" }));
    assert_eq!(ask(&api, "capture/save/plan", json!({ "id": id }))["path"], json!(saved_dir.join("again.png").to_string_lossy()));

    // a file opened is that file: renamed, it is opened again by its new path alone
    let opened_id = ask(&api, "capture/open", json!({ "path": other.to_string_lossy() }))["id"].as_str().unwrap().to_string();
    assert_eq!(opened_id, other_id);
    let outside = dir.join("outside.png");
    std::fs::copy(&other, &outside).unwrap();
    let opened_id = ask(&api, "capture/open", json!({ "path": outside.to_string_lossy() }))["id"].as_str().unwrap().to_string();
    ask(&api, "capture/name/set", json!({ "id": opened_id, "name": "moved" }));
    let moved = dir.join("moved.png");
    assert!(!outside.exists() && moved.is_file());
    assert_eq!(ask(&api, "capture/open", json!({ "path": moved.to_string_lossy() }))["id"], json!(opened_id));

    // a recording: its video renamed, and played from there
    ask(&api, "config/set", json!({ "key": "record.format", "value": "gif" }));
    ask(&api, "record/start", json!({ "rect": { "x": 0, "y": 700, "width": 160, "height": 80 }, "fps": 20 }));
    std::thread::sleep(std::time::Duration::from_millis(250));
    let record_id = ask(&api, "record/stop", json!({}))["id"].as_str().unwrap().to_string();
    let renamed = ask(&api, "capture/name/set", json!({ "id": record_id, "name": "demo" }));
    let video = saved_dir.join("demo.gif");
    let tab = tab_of(&renamed, &record_id);
    assert!(video.is_file());
    assert_eq!((tab["saved"]["path"].clone(), tab["record"]["path"].clone()), (json!(video.to_string_lossy()), json!(video.to_string_lossy())));
    assert!(matches!(api.file_get(&format!("record/{record_id}")), Ok(FileGot::Path(_, played)) if played == video));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rectangle_of_the_frozen_screens_is_of_the_desktop_or_of_one_screen() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("frozen");
    let api = Api::open(&dir).unwrap();
    // the rectangle of the desktop: what stands outside every screen is cut away
    let frozen = ask(&api, "frozen/take", json!({}));
    let token = frozen["token"].as_str().unwrap().to_string();
    let screen = &frozen["screenList"][0];
    assert!(screen["file"].as_str().unwrap().starts_with(&format!("frozen/{token}/")));
    let taken = ask(&api, "frozen/crop", json!({ "token": token, "rect": { "x": 1500, "y": 800, "width": 300, "height": 300 } }));
    let tab = &taken["session"]["tabList"][0];
    assert_eq!((tab["width"].as_u64(), tab["height"].as_u64()), (Some(100), Some(100)));
    assert_eq!(taken["session"]["rectLast"], json!({ "x": 1500, "y": 800, "width": 100, "height": 100 }));
    // the screens are let go with it
    assert_eq!(refused(&api, "frozen/crop", json!({ "token": token, "rect": { "x": 0, "y": 0, "width": 10, "height": 10 } })), -2);

    // of one screen, in its own pixels
    let token = ask(&api, "frozen/take", json!({}))["token"].as_str().unwrap().to_string();
    let taken = ask(&api, "frozen/crop", json!({ "token": token, "screenId": "1", "rect": { "x": 10, "y": 20, "width": 30, "height": 40 } }));
    assert_eq!(taken["session"]["rectLast"], json!({ "x": 10, "y": 20, "width": 30, "height": 40 }));
    let token = ask(&api, "frozen/take", json!({}))["token"].as_str().unwrap().to_string();
    assert_eq!(refused(&api, "frozen/crop", json!({ "token": token, "rect": { "x": 5000, "y": 0, "width": 10, "height": 10 } })), -1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_capture_is_sent_to_a_folder_moved_or_copied_and_a_file_of_its_name_there_is_chosen_for() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("send");
    let api = Api::open(&dir).unwrap();
    let folder = |name: &str| {
        let path = dir.join("out").join(name);
        std::fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().to_string()
    };
    let (a, b, c) = (folder("a"), folder("b"), folder("c"));
    let id = ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 0, "y": 0, "width": 40, "height": 30 } }))["id"].as_str().unwrap().to_string();
    let tab = |answer: &Value| answer["session"]["tabList"].as_array().unwrap().iter().find(|one| one["id"] == json!(id)).cloned().unwrap();

    // never saved: written there, and bound to it
    let plan = ask(&api, "capture/send/plan", json!({ "idList": [id], "folder": a, "mode": "move" }));
    assert_eq!(plan["itemList"][0]["action"], json!("save"));
    assert_eq!(plan["clashCount"], json!(0));
    let sent = ask(&api, "capture/send", json!({ "id": id, "folder": a, "mode": "move" }));
    assert_eq!(sent["result"], json!("saved"));
    let in_a = std::path::Path::new(&a).join(format!("{}.png", tab(&sent)["name"].as_str().unwrap()));
    assert!(in_a.is_file());
    assert_eq!(tab(&sent)["saved"]["path"], json!(in_a.to_string_lossy()));

    // moved: the file goes, the capture with it
    let sent = ask(&api, "capture/send", json!({ "id": id, "folder": b, "mode": "move" }));
    assert_eq!(sent["result"], json!("moved"));
    let in_b = std::path::Path::new(&b).join(in_a.file_name().unwrap());
    assert!(!in_a.exists() && in_b.is_file());
    assert_eq!(tab(&sent)["saved"]["path"], json!(in_b.to_string_lossy()));
    assert_eq!(tab(&sent)["isDirty"], json!(false));
    // already there
    assert_eq!(refused(&api, "capture/send", json!({ "id": id, "folder": b, "mode": "move" })), -3);
    assert_eq!(ask(&api, "capture/send/plan", json!({ "idList": [id], "folder": b, "mode": "move" }))["itemList"][0]["problem"], json!("it is in that folder already"));

    // copied: a file there, the capture stays bound to its own
    let sent = ask(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "copy" }));
    assert_eq!(sent["result"], json!("copied"));
    let in_c = std::path::Path::new(&c).join(in_a.file_name().unwrap());
    assert!(in_c.is_file() && in_b.is_file());
    assert_eq!(tab(&sent)["saved"]["path"], json!(in_b.to_string_lossy()));

    // a file of its name there: shown to compare, and chosen for
    let plan = ask(&api, "capture/send/plan", json!({ "idList": [id], "folder": c, "mode": "copy" }));
    assert_eq!(plan["clashCount"], json!(1));
    let clash = &plan["itemList"][0]["clash"];
    assert_eq!((clash["width"].as_u64(), clash["height"].as_u64()), (Some(40), Some(30)));
    assert!(matches!(api.file_get(clash["preview"].as_str().unwrap()), Ok(FileGot::Path(..))));
    let both_path = plan["itemList"][0]["bothPath"].as_str().unwrap().to_string();
    assert!(both_path.ends_with("_2.png"), "{both_path}");
    assert_eq!(refused(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "copy" })), -3);
    assert_eq!(ask(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "copy", "onClash": "skip" }))["result"], json!("skipped"));
    assert_eq!(ask(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "copy", "onClash": "both" }))["path"], json!(both_path));
    assert!(std::path::Path::new(&both_path).is_file());
    std::fs::write(&in_c, b"another").unwrap();
    assert_eq!(ask(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "copy", "onClash": "replace" }))["result"], json!("copied"));
    assert_ne!(std::fs::read(&in_c).unwrap(), b"another");

    // moved beside a file of its name: the capture takes the name of its file
    let sent = ask(&api, "capture/send", json!({ "id": id, "folder": c, "mode": "move", "onClash": "both" }));
    assert!(tab(&sent)["name"].as_str().unwrap().ends_with("_3"), "{}", tab(&sent)["name"]);
    assert!(!in_b.exists());

    // the folders: gone through, and the places to start from, those sent to first
    let listed = ask(&api, "folder/list", json!({ "path": dir.join("out").to_string_lossy() }));
    assert_eq!(listed["folderList"].as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect::<Vec<_>>(), vec!["a", "b", "c"]);
    let place_list = ask(&api, "folder/places", json!({}))["placeList"].clone();
    assert_eq!(place_list[0], json!({ "path": c, "group": "recent" }));
    assert_eq!(refused(&api, "capture/send/plan", json!({ "idList": [id], "folder": dir.join("none").to_string_lossy() })), -2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_is_found_through_file_search_when_it_runs() {
    let dir = data_dir("file-search");
    let api = Api::open(&dir).unwrap();
    // File Search not running: said why, a folder is still gone through
    let file = dir.join("FileSearch").join("api.json");
    unsafe { std::env::set_var("FSCH_API_FILE", &file) };
    let state = ask(&api, "fileSearch/state", json!({}));
    assert_eq!(state["isFound"], json!(false));
    assert!(state["why"].as_str().unwrap().starts_with("File Search is not running"));
    assert_eq!(state["isStartable"], json!(false));
    assert_eq!(refused(&api, "folder/search", json!({ "text": "docs" })), -3);
    // File Search serving (a stand-in answering as it does)
    let handler: common_local_service::Handler = std::sync::Arc::new(|name: &str, param: &Value| match name {
        "app/info" => json!({ "code": 0, "data": {} }),
        "search/simple" => {
            assert_eq!(param["kind"], json!("folder"));
            json!({ "code": 0, "data": { "total": 1, "ms": 2, "rowList": [{ "path": "Z:\\docs", "name": "docs", "folder": "Z:\\", "isDir": true, "size": 0, "mtime": 0 }] } })
        }
        _ => json!({ "code": -4, "message": "not offered" }),
    });
    let service = common_local_service::serve(file.clone(), "0.0.1", &["app/info", "search/simple"], handler).unwrap();
    let state = ask(&api, "fileSearch/state", json!({}));
    assert_eq!(state["isFound"], json!(true));
    // where it runs from is remembered, to start it later
    assert_eq!(state["isStartable"], json!(true));
    let found = ask(&api, "folder/search", json!({ "text": "docs" }));
    assert_eq!(found["rowList"], json!([{ "path": "Z:\\docs", "name": "docs", "folder": "Z:\\" }]));
    service.stop();
    assert_eq!(ask(&api, "fileSearch/state", json!({}))["isStartable"], json!(true));
    unsafe { std::env::remove_var("FSCH_API_FILE") };
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_picture_compressed_is_saved_in_place_in_another_format_or_as_a_new_tab() {
    if !stand_in() {
        return;
    }
    use base64::Engine;
    let dir = data_dir("compress");
    let api = Api::open(&dir).unwrap();
    let save_dir = dir.join("saved");
    ask(&api, "config/set", json!({ "key": "save.dir", "value": save_dir.to_string_lossy() }));
    let taken = ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 200, "y": 100, "width": 64, "height": 48 } }));
    let id = taken["id"].as_str().unwrap().to_string();
    let saved = ask(&api, "capture/save", json!({ "id": id }));
    let png_path = std::path::PathBuf::from(saved["path"].as_str().unwrap());
    let tab = |answer: &Value, id: &str| answer["session"]["tabList"].as_array().unwrap().iter().find(|one| one["id"] == json!(id)).cloned().unwrap();
    assert_eq!(tab(&saved, &id)["fileSize"], json!(std::fs::metadata(&png_path).unwrap().len()));

    // a PNG of fewer colors, made by the core from the picture the page hands in
    let picture = std::fs::read(&png_path).unwrap();
    let fewer = api.call_bytes("image/encode", &json!({ "format": "png", "colorCount": 16 }), &picture);
    assert_eq!(fewer["code"], json!(0), "{}", fewer["message"]);
    assert!(fewer["data"]["colorCount"].as_u64().unwrap() <= 16);
    let fewer = base64::engine::general_purpose::STANDARD.decode(fewer["data"]["base64"].as_str().unwrap()).unwrap();
    // in place, the same format: its file written over with exactly those bytes
    let applied = api.call_bytes("capture/compress/apply", &json!({ "id": id, "mode": "replace", "format": "png" }), &fewer);
    assert_eq!(applied["code"], json!(0), "{}", applied["message"]);
    assert_eq!(std::fs::read(&png_path).unwrap(), fewer);
    assert_eq!(tab(&applied["data"], &id)["isDirty"], json!(false));

    // in place as JPEG: name.png becomes name.jpg, the PNG taken away, the tab bound to the JPEG
    let frame = scap::image_ops::decode(&picture).unwrap();
    let jpeg = scap::image_ops::jpeg_encode(&frame, 40).unwrap();
    let applied = api.call_bytes("capture/compress/apply", &json!({ "id": id, "mode": "replace", "format": "jpg" }), &jpeg);
    assert_eq!(applied["code"], json!(0), "{}", applied["message"]);
    let jpg_path = png_path.with_extension("jpg");
    assert!(jpg_path.is_file() && !png_path.exists());
    assert_eq!(std::fs::read(&jpg_path).unwrap(), jpeg);
    let now = tab(&applied["data"], &id);
    assert_eq!(now["saved"]["path"], json!(jpg_path.to_string_lossy()));
    assert_eq!((now["isDirty"].clone(), now["annotationList"].clone()), (json!(false), json!([])));

    // as a new image: beside it, under a free name, a tab of its own bound to it
    let webp = scap::image_ops::webp_encode(&frame).unwrap();
    let made = api.call_bytes("capture/compress/apply", &json!({ "id": id, "mode": "new", "format": "webp", "suffix": "q80" }), &webp);
    assert_eq!(made["code"], json!(0), "{}", made["message"]);
    let new_id = made["data"]["id"].as_str().unwrap().to_string();
    assert_ne!(new_id, id);
    let webp_path = save_dir.join(format!("{}_q80.webp", now["name"].as_str().unwrap()));
    assert_eq!(made["data"]["path"], json!(webp_path.to_string_lossy()));
    assert_eq!(tab(&made["data"], &new_id)["saved"]["path"], json!(webp_path.to_string_lossy()));
    assert_eq!(made["data"]["session"]["activeId"], json!(new_id));

    // in place over another file of that name: refused, nothing written over
    std::fs::write(&png_path, b"another").unwrap();
    let refused_answer = api.call_bytes("capture/compress/apply", &json!({ "id": id, "mode": "replace", "format": "png" }), &fewer);
    assert_eq!(refused_answer["code"], json!(-3));
    assert_eq!(std::fs::read(&png_path).unwrap(), b"another");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whiteboard_is_a_new_tab_of_one_color_and_its_size_is_kept_within_bounds() {
    let dir = data_dir("whiteboard");
    let api = Api::open(&dir).unwrap();
    let made = ask(&api, "capture/blank", json!({ "width": 1280, "height": 720, "color": "#1e1e1e", "grid": "dots", "gridSize": 32 }));
    let id = made["id"].as_str().unwrap();
    let tab = &made["session"]["tabList"][0];
    assert_eq!((tab["width"].as_u64(), tab["height"].as_u64(), tab["mode"].as_str()), (Some(1280), Some(720), Some("whiteboard")));
    assert_eq!(made["session"]["activeId"], json!(id));
    assert_eq!(tab["isDirty"], json!(true));
    match api.file_get(&format!("capture/{id}/head")).unwrap() {
        FileGot::Path(_, file) => {
            let frame = scap::image_ops::decode(&std::fs::read(file).unwrap()).unwrap();
            // the ground, and a dot of the grid lighter than it
            assert_eq!(&frame.bgra[..4], &[0x1e, 0x1e, 0x1e, 255]);
            let at = (16 * 1280 + 16) * 4;
            assert!(frame.bgra[at] > 0x1e);
        }
        FileGot::Bytes(..) => panic!("an image is a file"),
    }
    assert_eq!(refused(&api, "capture/blank", json!({ "width": 8, "height": 720 })), -1);
    assert_eq!(refused(&api, "capture/blank", json!({ "width": 16384, "height": 16384 })), -1);
    assert_eq!(refused(&api, "capture/blank", json!({ "width": 100, "height": 100, "color": "red" })), -1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the store remembers of the items it read or wrote (store.rs: a write asks the workspace for nothing
/// it knows) is asked of the workspace again when it no longer holds: an item made or removed by another
/// copy of the app on the same folder. And the session, written at every change of the tabs, keeps one
/// event of its writes, not one a write.
#[test]
fn what_the_store_remembers_is_asked_again_when_it_no_longer_holds() {
    if !stand_in() {
        return;
    }
    let dir = data_dir("remembered");
    let api = Api::open(&dir).unwrap();
    // another copy makes the first items of the workspace: this one, which read it empty, writes over them
    let other = Api::open(&dir).unwrap();
    ask(&other, "capture/take", json!({ "mode": "region", "rect": { "x": 0, "y": 0, "width": 200, "height": 100 } }));
    let first = ask(&api, "capture/take", json!({ "mode": "region", "rect": { "x": 10, "y": 10, "width": 300, "height": 200 } }));
    let first_id = first["id"].as_str().unwrap().to_string();
    let version = first["session"]["tabList"][0]["imageVersion"].as_str().unwrap().to_string();
    assert!(api.file_get(&format!("capture/{first_id}/{version}")).is_ok());

    // another copy, which reads the workspace as it stands now, removes that capture for good
    let other = Api::open(&dir).unwrap();
    ask(&other, "tab/release", json!({ "id": first_id }));
    ask(&other, "trash/clear", json!({}));
    // its image is gone, and said so: no file of something else is answered
    assert!(api.file_get(&format!("capture/{first_id}/{version}")).is_err());
    // what is drawn over it is still kept: its item is made again
    let shape = json!({ "id": "s1", "kind": "rect", "x": 1, "y": 1, "w": 10, "h": 10 });
    let drawn = ask(&api, "capture/state/set", json!({ "id": first_id, "annotationList": [shape] }));
    assert_eq!(drawn["session"]["tabList"][0]["annotationList"].as_array().unwrap().len(), 1);
    // and removing it here, where it is remembered with its image, is no failure
    ask(&api, "tab/release", json!({ "id": first_id }));
    ask(&api, "trash/clear", json!({}));

    // the tabs changed many times: the session keeps the event of its last write alone
    let second_id = ask(&api, "capture/take", json!({ "mode": "window" }))["id"].as_str().unwrap().to_string();
    let third_id = ask(&api, "capture/take", json!({ "mode": "repeat" }))["id"].as_str().unwrap().to_string();
    for _ in 0..4 {
        ask(&api, "tab/activate", json!({ "id": second_id }));
        ask(&api, "tab/activate", json!({ "id": third_id }));
    }
    let object_root = dir.join("workspace").join(".doc-page").join("object-frontend");
    let captures = std::fs::read_dir(&object_root).unwrap().filter_map(|one| one.ok()).map(|one| one.path()).find(|one| one.to_string_lossy().ends_with("--Captures")).unwrap();
    let session_dir = std::fs::read_dir(captures.join("item").join("local").join("session")).unwrap().next().unwrap().unwrap().path();
    let meta = std::fs::read_to_string(session_dir.join("item.yaml")).unwrap();
    assert_eq!(meta.matches("eventType: updateInPlace").count(), 1, "{meta}");
    // read again from the files, the tabs are those
    let again = Api::open(&dir).unwrap();
    let session = ask(&again, "session/get", json!({}));
    assert_eq!(session["tabList"].as_array().unwrap().iter().map(|tab| tab["id"].as_str().unwrap().to_string()).collect::<Vec<_>>(), vec![second_id, third_id.clone()]);
    assert_eq!(session["activeId"], json!(third_id));
}
