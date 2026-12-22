//! The windows of Screen Capture (doc/scap_impl_window.md) over its core (the crate scap). They add
//! no logic of what a capture is: the pages call the apis of the core by their names through one
//! command (`api_call`, `api_call_bytes`), and read its files by one address (`scap:`). What is the
//! window's own is what only a window can do:
//!
//! ```text
//! the editor            `main`: the page index.html; closed, it stays in the tray
//! choosing a rectangle  `overlay`: one borderless window over every screen (the rectangle holding them),
//!                       showing the screens as they were when the capture was asked for (overlay.html):
//!                       a rectangle is dragged across screens
//! a screenshot delayed  `countdown`: how long until it is taken, in the corner of the screen; it never takes
//!                       the focus, and is kept out of what is read of the screen
//! a recording going     `record-frame` (a line around the rectangle, the pointer passes through) and
//!                       `record-bar` (pause, stop): both kept out of what is read of the screen
//! the tray              the commands of the whole app, and the way back to the editor
//! the keys of the system  the bindings `when: global` of the keyboard maps, registered with the system
//! the clipboard         an image put on it, an image taken from it; a text (the shapes copied) put on it, read
//! ```

// no console beside the window of a build that is delivered
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use scap::api::{Api, FileGot};
use scap::capture::{self, Rect};
use scap::hotkey::Stroke;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const MAIN: &str = "main";
const OVERLAY: &str = "overlay";
const COUNTDOWN: &str = "countdown";
const RECORD_BAR: &str = "record-bar";
const RECORD_FRAME: &str = "record-frame";

/// a rectangle being chosen on the frozen screens
struct OverlayJob {
    token: String,
    /// capture | record
    mode: String,
    /// the editor was in sight when the capture was asked for, and was hidden for it
    was_main_hidden: bool,
}

/// a screenshot asked for with a delay (`capture.delaySeconds`), not taken yet
struct Countdown {
    /// the command it runs at its end: capture/region, capture/screen, …
    api: String,
    ends_at: Instant,
    /// the editor was in sight when it was asked for, and was hidden for it
    was_main_hidden: bool,
    /// which countdown this is: the thread waiting for one that is over leaves the next alone
    seq: u64,
}

#[derive(Default)]
struct State {
    overlay: Option<OverlayJob>,
    countdown: Option<Countdown>,
    countdown_seq: u64,
    /// the words of the tray, as the editor said them in its language
    tray_word_by_api: HashMap<String, String>,
    /// the page of the overlay window is ready to be told
    is_overlay_loaded: bool,
    /// what the overlay window is told once its page is ready
    overlay_pending: Option<Value>,
    /// the keys of the system as they were registered: id of the shortcut -> (api, params)
    global_by_id: HashMap<u32, (String, Value)>,
    /// `[{ key, api, isRegistered, message }]`: what the settings show
    global_list: Vec<Value>,
    is_quitting: bool,
    /// the editor was in sight when a recording began, and comes back when it ends
    was_main_hidden_for_record: bool,
    /// the rectangle of a recording on the screen, before it starts and while it records
    record_area: Option<RecordArea>,
    /// the drag of the area going on: a drag ends when this changes
    area_drag_seq: u64,
}

struct Shell {
    core: Arc<Api>,
    state: Mutex<State>,
}

impl Shell {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn config(&self) -> Value {
        self.core.call("config/get", &Value::Null)["data"]["value"].clone()
    }
}

fn shell_of(app: &AppHandle) -> Arc<Shell> {
    Arc::clone(&app.state::<Arc<Shell>>())
}

/// the folder the data is in when nothing else is said: developed, `data-dev` of the repository;
/// delivered, the folder `data` beside the folder of the executable (a delivery replaces that folder
/// and never the data)
fn data_dir_default() -> PathBuf {
    if cfg!(debug_assertions) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("data-dev");
    }
    let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    exe_dir.parent().map(PathBuf::from).unwrap_or(exe_dir).join("data")
}

/// where the app keeps its data (doc/scap_core.md#the-data-folder): SCAP_DATA_DIR (read with ~ and the
/// variables of the environment; fixed, the app does not change it); else where the location file of
/// the default folder says (`data-location.yaml`, written when a person moves the data); else the default
fn data_location() -> (PathBuf, scap::api::Location) {
    let default_dir = data_dir_default();
    if let Some(said) = std::env::var_os("SCAP_DATA_DIR") {
        let said = said.to_string_lossy().to_string();
        let path = scap::data_dir::path_expand(&said).unwrap_or_else(|_| PathBuf::from(&said));
        return (path, scap::api::Location { default_dir, said, is_fixed: true, problem: String::new() });
    }
    let (path, said, problem) = scap::data_dir::location_read(&default_dir);
    (path, scap::api::Location { default_dir, said, is_fixed: false, problem })
}

/// The data moved to another folder (the settings, doc/scap_core.md#the-data-folder), then the app started
/// again on it. `start`: what the new folder begins with: current (the data copied there, checked) |
/// existing (the data it holds already) | empty. `old`: keep | delete (the data of the folder left,
/// removed at the next start, once nothing reads it).
#[tauri::command]
async fn data_change(app: AppHandle, path: String, start: String, old: String) -> Result<(), String> {
    let shell = shell_of(&app);
    let location = shell.core.location();
    if location.is_fixed {
        return Err("SCAP_DATA_DIR names the data folder of this copy: it is not changed here".to_string());
    }
    let current = shell.core.data_dir().to_path_buf();
    let target = if path.trim().is_empty() { location.default_dir.clone() } else { scap::data_dir::path_expand(&path).map_err(|error| error.message)? };
    if target == current {
        return Err("the data is in that folder already".to_string());
    }
    let held = scap::data_dir::inspect(&target);
    let is_held = held["hasData"].as_bool().unwrap_or(false);
    let copy_current = current.clone();
    let copy_target = target.clone();
    match start.as_str() {
        "current" => {
            if is_held {
                return Err(format!("{} holds data of the app already: use it, or choose another folder", target.display()));
            }
            tauri::async_runtime::spawn_blocking(move || scap::data_dir::workspace_copy(&copy_current, &copy_target))
                .await
                .map_err(|error| error.to_string())?
                .map_err(|error| error.message)?;
        }
        "existing" if !is_held => return Err(format!("{} holds no data of the app", target.display())),
        "existing" => {}
        "empty" if is_held => return Err(format!("{} holds data of the app: use it, or choose another folder", target.display())),
        "empty" => std::fs::create_dir_all(&target).map_err(|error| format!("{} could not be made: {error}", target.display()))?,
        other => return Err(format!("a new data folder starts with the current data, its own or nothing, not {other}")),
    }
    let said = if target == location.default_dir { String::new() } else { path.trim().to_string() };
    let pending = if old == "delete" { vec![current] } else { Vec::new() };
    scap::data_dir::location_write(&location.default_dir, &said, &pending).map_err(|error| error.message)?;
    app_restart(&app);
    Ok(())
}

/// the app started again: a new process, told to wait for this one to end (one copy at a time), then
/// this one quits (its icon taken out of the tray)
fn app_restart(app: &AppHandle) {
    if let Ok(exe) = std::env::current_exe() {
        let arg_list: Vec<String> = std::env::args().skip(1).filter(|arg| arg != "--hidden" && arg != "--quit").collect::<Vec<String>>();
        let mut kept = Vec::new();
        let mut skip = false;
        for arg in arg_list {
            if skip {
                skip = false;
                continue;
            }
            if arg == "--after" {
                skip = true;
                continue;
            }
            kept.push(arg);
        }
        let _ = std::process::Command::new(exe).args(kept).arg("--after").arg(std::process::id().to_string()).spawn();
    }
    shell_of(app).state().is_quitting = true;
    app.exit(0);
}

/// a window of the app hidden and shown at once (no fading): what is hidden for a capture is not in it
fn window_plain(window: &WebviewWindow) {
    #[cfg(windows)]
    if let Ok(handle) = window.hwnd() {
        capture::window_plain(handle.0 as isize);
    }
    #[cfg(not(windows))]
    let _ = window;
}

// ---- the editor ------------------------------------------------------------------------------------

fn main_make(app: &AppHandle, is_shown: bool) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default()).title("Screen Capture").inner_size(1180.0, 760.0).min_inner_size(640.0, 420.0).resizable(true).visible(is_shown).build()?;
    window_plain(&window);
    Ok(window)
}

fn main_show(app: &AppHandle) {
    let window = match app.get_webview_window(MAIN) {
        Some(window) => window,
        None => match main_make(app, true) {
            Ok(window) => window,
            Err(_) => return,
        },
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// whether the editor is in sight (shown, and not minimized)
fn main_is_seen(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN).is_some_and(|window| window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false))
}

/// the editor taken out of sight before the screen is read, when a person wants it so; whether it was
fn main_hide_for_capture(app: &AppHandle, shell: &Shell) -> bool {
    if !main_is_seen(app) || !shell.config()["capture.isWindowHidden"].as_bool().unwrap_or(true) {
        return false;
    }
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    // the system draws the screen without it before the screen is read
    std::thread::sleep(Duration::from_millis(140));
    true
}

/// something said in the editor: `text` in English with `{path}` where the path stands, which the page
/// says in its own language
fn notice(app: &AppHandle, tone: &str, text: &str, path: Option<&str>) {
    let _ = app.emit_to(MAIN, "scap:notice", json!({ "tone": tone, "text": text, "path": path }));
}

fn session_tell(app: &AppHandle, answer: &Value) {
    let _ = app.emit_to(MAIN, "scap:session", json!({ "id": answer["id"], "session": answer["session"] }));
}

/// an api of the core whose failure is said in the editor; its data when it went well
fn core_ask(app: &AppHandle, shell: &Shell, name: &str, param: Value) -> Option<Value> {
    let answer = shell.core.call(name, &param);
    if answer["code"] == json!(0) {
        return Some(answer["data"].clone());
    }
    notice(app, "error", answer["message"].as_str().unwrap_or("it was refused"), None);
    None
}

// ---- the clipboard ---------------------------------------------------------------------------------

/// An image put on the clipboard (the file it is in, read), with the name of its tab as its title: a program
/// taking it can call it so (common-clipboard). Written as a PNG of its pixels alone: what else its file
/// keeps (a drawing to be edited again) is not given to whoever pastes it
fn clipboard_image_set(image: &[u8], name: &str) -> Result<(), String> {
    let frame = scap::image_ops::decode(image).map_err(|error| error.message)?;
    let png = scap::image_ops::png_encode(&frame, true).map_err(|error| error.message)?;
    common_clipboard::picture_set(&common_clipboard::Picture { width: frame.width, height: frame.height, rgba: &frame.rgba(), png: &png }, name).map_err(|error| error.message)
}

/// a text put on the clipboard: the shapes copied from an image, as the page writes them
fn clipboard_text_set(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the text is not UTF-8".to_string())?;
    common_clipboard::text_set(text).map_err(|error| error.message)
}

fn clipboard_image_get() -> Result<Vec<u8>, String> {
    let image = common_clipboard::picture_get().map_err(|error| error.message)?.ok_or_else(|| "The clipboard holds no image.".to_string())?;
    let frame = capture::Frame::from_rgba(image.width, image.height, image.rgba);
    scap::image_ops::png_encode(&frame, true).map_err(|error| error.message)
}

// ---- a capture -------------------------------------------------------------------------------------

/// what follows a capture taken: the editor told, the image copied or saved at once when a person
/// wants it so, the editor shown
fn capture_after(app: &AppHandle, shell: &Shell, answer: &Value, was_main_hidden: bool) {
    session_tell(app, answer);
    let config = shell.config();
    let id = answer["id"].as_str().unwrap_or("");
    let capture = answer["session"]["tabList"].as_array().and_then(|list| list.iter().find(|tab| tab["id"] == answer["id"])).cloned().unwrap_or(Value::Null);
    if config["capture.isCopied"].as_bool().unwrap_or(false) {
        let copied = match shell.core.file_get(&format!("capture/{id}/{}", capture["imageVersion"].as_str().unwrap_or("head"))) {
            Ok(FileGot::Path(_, file)) => std::fs::read(file).map_err(|error| error.to_string()).and_then(|png| clipboard_image_set(&png, capture["name"].as_str().unwrap_or(""))),
            _ => Err("the image is gone".to_string()),
        };
        if let Err(message) = copied {
            notice(app, "error", &message, None);
        }
    }
    if config["capture.isSavedAtOnce"].as_bool().unwrap_or(false) {
        if let Some(saved) = core_ask(app, shell, "capture/save", json!({ "id": id })) {
            session_tell(app, &saved);
            notice(app, "success", "Saved: {path}", saved["path"].as_str());
        }
    }
    if config["capture.isWindowShown"].as_bool().unwrap_or(true) || was_main_hidden {
        main_show(app);
    }
}

/// the screen, the window in front, or the last rectangle again: read at once, no rectangle to choose.
/// `was_main_hidden`: the editor was hidden already, as the countdown before it began
fn capture_direct(app: &AppHandle, mode: &str, was_main_hidden: bool) {
    let shell = shell_of(app);
    if shell.state().overlay.is_some() {
        return;
    }
    let was_main_hidden = main_hide_for_capture(app, &shell) || was_main_hidden;
    match core_ask(app, &shell, "capture/take", json!({ "mode": mode })) {
        Some(answer) => capture_after(app, &shell, &answer, was_main_hidden),
        None => {
            if was_main_hidden {
                main_show(app);
            }
        }
    }
}

/// a screenshot taken now, by its command
fn capture_run(app: &AppHandle, api: &str, was_main_hidden: bool) {
    match api {
        "capture/region" if !shell_of(app).core.is_recording() => overlay_begin(app, "capture", was_main_hidden),
        // a recording began while it was counted down: no rectangle is chosen over it
        "capture/region" => {
            if was_main_hidden {
                main_show(app);
            }
        }
        _ => capture_direct(app, api.trim_start_matches("capture/"), was_main_hidden),
    }
}

// ---- a screenshot after a delay --------------------------------------------------------------------

fn delay_seconds(shell: &Shell) -> f64 {
    shell.config()["capture.delaySeconds"].as_f64().unwrap_or(0.0).max(0.0)
}

/// A screenshot asked for: taken now, or after the delay set. Asked for again while one is counted down,
/// it is taken now
fn capture_ask(app: &AppHandle, api: &str) {
    let shell = shell_of(app);
    if shell.state().overlay.is_some() || (api == "capture/region" && shell.core.is_recording()) {
        return;
    }
    if let Some(going) = countdown_take(app, None) {
        capture_run(app, api, going.was_main_hidden);
        return;
    }
    let seconds = delay_seconds(&shell);
    if seconds > 0.0 { countdown_begin(app, &shell, api, Duration::from_secs_f64(seconds)) } else { capture_run(app, api, false) }
}

fn countdown_begin(app: &AppHandle, shell: &Shell, api: &str, delay: Duration) {
    // out of the way from the start: what is to be captured is prepared meanwhile
    let was_main_hidden = main_hide_for_capture(app, shell);
    let ends_at = Instant::now() + delay;
    let seq = {
        let mut state = shell.state();
        state.countdown_seq += 1;
        let seq = state.countdown_seq;
        state.countdown = Some(Countdown { api: api.to_string(), ends_at, was_main_hidden, seq });
        seq
    };
    let waiting = app.clone();
    std::thread::spawn(move || {
        loop {
            let left = ends_at.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(100)));
            // given up, or taken before its time
            if shell_of(&waiting).state().countdown.as_ref().is_none_or(|going| going.seq != seq) {
                return;
            }
        }
        if let Some(going) = countdown_take(&waiting, Some(seq)) {
            capture_run(&waiting, &going.api, going.was_main_hidden);
        }
    });
    countdown_show(app);
    // over before its window was there
    if shell.state().countdown.is_none() {
        countdown_close(app);
    }
}

/// the countdown ended, its window off the screen (`seq`: that one alone)
fn countdown_take(app: &AppHandle, seq: Option<u64>) -> Option<Countdown> {
    let going = {
        let shell = shell_of(app);
        let mut state = shell.state();
        if seq.is_some_and(|seq| state.countdown.as_ref().is_none_or(|going| going.seq != seq)) {
            return None;
        }
        state.countdown.take()?
    };
    countdown_close(app);
    // the system draws the screen without it before the screen is read
    std::thread::sleep(Duration::from_millis(140));
    Some(going)
}

fn countdown_close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(COUNTDOWN) {
        let _ = window.destroy();
    }
}

/// The window of the countdown, at the bottom right of the screen the pointer is on. It never takes the
/// focus, neither shown nor pressed: a menu opened for the picture stays open
fn countdown_show(app: &AppHandle) {
    if app.get_webview_window(COUNTDOWN).is_some() {
        return;
    }
    let made = WebviewWindowBuilder::new(app, COUNTDOWN, WebviewUrl::App("countdown.html".into()))
        .title("Screen Capture: counting down")
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .content_protected(true)
        .build();
    let Ok(window) = made else { return };
    window_plain(&window);
    let screen_list = capture::screen_list().unwrap_or_default();
    let (x, y) = capture::pointer_position();
    if let Some(screen) = capture::screen_at(&screen_list, x, y) {
        let px = |points: f64| (points * screen.scale).round() as i32;
        let (width, height) = (px(300.0), px(44.0));
        // above the taskbar
        overlay_place(&window, &Rect::new(screen.rect.right() - width - px(20.0), screen.rect.bottom() - height - px(68.0), width as u32, height as u32));
    }
    #[cfg(windows)]
    let is_shown = window.hwnd().is_ok_and(|handle| capture::window_show_behind_focus(handle.0 as isize));
    #[cfg(not(windows))]
    let is_shown = false;
    if !is_shown {
        let _ = window.show();
    }
}

/// what the window of the countdown shows: `{ leftMs }`, or null
#[tauri::command]
fn countdown_state(shell: tauri::State<'_, Arc<Shell>>) -> Value {
    shell.state().countdown.as_ref().map(|going| json!({ "leftMs": going.ends_at.saturating_duration_since(Instant::now()).as_millis() as u64 })).unwrap_or(Value::Null)
}

/// a button of the countdown: the screenshot taken now, or given up
#[tauri::command]
async fn countdown_end(app: AppHandle, is_now: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(going) = countdown_take(&app, None) else { return };
        if is_now {
            capture_run(&app, &going.api, going.was_main_hidden);
        } else if going.was_main_hidden {
            main_show(&app);
        }
    })
    .await
    .map_err(|error| error.to_string())
}

/// the delay chosen in the tray: the setting written, the editor told
fn delay_set(app: &AppHandle, seconds: u32) {
    let shell = shell_of(app);
    if let Some(config) = core_ask(app, &shell, "config/set", json!({ "key": "capture.delaySeconds", "value": seconds })) {
        let _ = app.emit_to(MAIN, "scap:config", config);
    }
    // pressed, an entry of the system's menu changes its own mark: drawn again as the setting is
    tray_refresh(app);
}

// ---- choosing a rectangle --------------------------------------------------------------------------

/// a window placed over a rectangle of the desktop, in its pixels
fn overlay_place(window: &WebviewWindow, rect: &Rect) {
    // over screens of other scalings the system may give it another size as it moves (the scaling of a
    // window is that of the screen holding the most of it): said again until it holds
    for _ in 0..3 {
        let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = window.set_size(PhysicalSize::new(rect.width, rect.height));
        let fits = window.outer_size().is_ok_and(|size| size.width == rect.width && size.height == rect.height) && window.outer_position().is_ok_and(|position| position.x == rect.x && position.y == rect.y);
        if fits {
            break;
        }
    }
}

/// the window a rectangle is chosen in: one over every screen, so a drag goes across them
fn overlay_ensure(app: &AppHandle, rect: &Rect) -> tauri::Result<WebviewWindow> {
    let window = match app.get_webview_window(OVERLAY) {
        Some(window) => window,
        None => WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("overlay.html".into()))
            .title("Screen Capture: choose a rectangle")
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .visible(false)
            .focused(false)
            .build()
            .inspect(window_plain)?,
    };
    overlay_place(&window, rect);
    Ok(window)
}

/// the window made before it is needed, its page loaded: a key answers at once
fn overlay_warm(app: &AppHandle) {
    if let Ok(screen_list) = capture::screen_list() {
        let _ = overlay_ensure(app, &capture::desktop_rect(&screen_list));
    }
}

fn overlay_end(app: &AppHandle) {
    let _ = app.emit_to(OVERLAY, "scap:overlay", json!({ "kind": "end" }));
    if let Some(window) = app.get_webview_window(OVERLAY) {
        let _ = window.hide();
    }
}

/// every screen frozen and shown over itself in one window, for a rectangle to be chosen (mode: capture | record)
fn overlay_begin(app: &AppHandle, mode: &str, was_main_hidden: bool) {
    let shell = shell_of(app);
    if shell.state().overlay.is_some() {
        return;
    }
    let was_main_hidden = main_hide_for_capture(app, &shell) || was_main_hidden;
    let Some(frozen) = core_ask(app, &shell, "frozen/take", json!({})) else {
        if was_main_hidden {
            main_show(app);
        }
        return;
    };
    let token = frozen["token"].as_str().unwrap_or("").to_string();
    let screen_list: Vec<capture::Screen> = frozen["screenList"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|screen| Some(capture::Screen { id: screen["id"].as_str()?.to_string(), name: String::new(), rect: Rect::of(&screen["rect"]).ok()?, scale: 1.0, is_primary: false }))
        .collect();
    let desktop = capture::desktop_rect(&screen_list);
    shell.state().overlay = Some(OverlayJob { token: token.clone(), mode: mode.to_string(), was_main_hidden });
    if overlay_ensure(app, &desktop).is_err() {
        shell.state().overlay = None;
        core_ask(app, &shell, "frozen/drop", json!({ "token": token }));
        if was_main_hidden {
            main_show(app);
        }
        return;
    }
    // the page draws each screen where it stands in the window: the desktop's corner is the window's
    let payload = json!({ "token": token, "mode": mode, "desktop": desktop.view(), "screenList": frozen["screenList"] });
    let is_loaded = shell.state().is_overlay_loaded;
    if is_loaded {
        let _ = app.emit_to(OVERLAY, "scap:overlay", payload);
    } else {
        shell.state().overlay_pending = Some(payload);
    }
}

/// the page of the overlay window is ready to be told what to show
#[tauri::command]
fn overlay_loaded(window: WebviewWindow, shell: tauri::State<'_, Arc<Shell>>) {
    let pending = {
        let mut state = shell.state();
        state.is_overlay_loaded = true;
        state.overlay_pending.take()
    };
    if let Some(payload) = pending {
        let _ = window.emit_to(OVERLAY, "scap:overlay", payload);
    }
}

/// the overlay window has drawn the screens: shown now, so the screen never flashes, and given the keys
#[tauri::command]
fn overlay_ready(window: WebviewWindow, shell: tauri::State<'_, Arc<Shell>>, token: String) {
    if !shell.state().overlay.as_ref().is_some_and(|job| job.token == token) {
        return;
    }
    let _ = window.show();
    let _ = window.set_always_on_top(true);
    let _ = window.set_focus();
}

#[tauri::command]
async fn overlay_cancel(app: AppHandle, token: String) -> Result<(), String> {
    let shell = shell_of(&app);
    let Some(job) = ({
        let mut state = shell.state();
        if state.overlay.as_ref().is_some_and(|job| job.token == token) { state.overlay.take() } else { None }
    }) else {
        return Ok(());
    };
    overlay_end(&app);
    shell.core.call("frozen/drop", &json!({ "token": job.token }));
    if job.was_main_hidden {
        main_show(&app);
    }
    Ok(())
}

/// a rectangle was chosen, in the pixels of the desktop (it may reach across screens)
#[tauri::command]
async fn overlay_done(app: AppHandle, token: String, rect: Value) -> Result<(), String> {
    let shell = shell_of(&app);
    let Some(job) = ({
        let mut state = shell.state();
        if state.overlay.as_ref().is_some_and(|job| job.token == token) { state.overlay.take() } else { None }
    }) else {
        return Ok(());
    };
    overlay_end(&app);
    tauri::async_runtime::spawn_blocking(move || {
        if job.mode == "record" {
            shell.core.call("frozen/drop", &json!({ "token": job.token }));
            let Ok(rect) = Rect::of(&rect) else {
                if job.was_main_hidden {
                    main_show(&app);
                }
                return;
            };
            // the overlay is off the screen before the first frame is read
            std::thread::sleep(Duration::from_millis(120));
            area_begin(&app, &shell, rect, job.was_main_hidden);
            return;
        }
        match core_ask(&app, &shell, "frozen/crop", json!({ "token": job.token, "rect": rect })) {
            Some(answer) => capture_after(&app, &shell, &answer, job.was_main_hidden),
            None => {
                if job.was_main_hidden {
                    main_show(&app);
                }
            }
        }
    })
    .await
    .map_err(|error| error.to_string())
}

// ---- a recording -----------------------------------------------------------------------------------

fn record_windows_close(app: &AppHandle) {
    for label in [RECORD_BAR, RECORD_FRAME] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.destroy();
        }
    }
}

/// the rectangle a recording reads, on the screen before it starts (`isRecording` false: moved and
/// resized, started by Start) and while it records (moved, its size kept)
#[derive(Debug, Clone, Copy)]
struct RecordArea {
    rect: Rect,
    is_recording: bool,
}

/// the edge around the rectangle, in the pixels of the page: the frame's window is the rectangle and
/// this edge on each side, its line just outside the rectangle, its handles on the edge
const AREA_EDGE: f64 = 10.0;

fn area_scale_at(rect: &Rect) -> f64 {
    let screen_list = capture::screen_list().unwrap_or_default();
    capture::screen_at(&screen_list, rect.x + rect.width as i32 / 2, rect.y + rect.height as i32 / 2).map(|screen| screen.scale).unwrap_or(1.0)
}

/// the frame and the bar of the area made (when missing) and put where the rectangle is
fn area_show(app: &AppHandle, area: RecordArea) {
    let make = |label: &str, url: &str| -> Option<WebviewWindow> {
        if let Some(window) = app.get_webview_window(label) {
            return Some(window);
        }
        let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
            .title("Screen Capture: recording")
            .decorations(false)
            .transparent(true)
            .resizable(false)
            .shadow(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .content_protected(true)
            .build()
            .ok()?;
        window_plain(&window);
        Some(window)
    };
    let frame = make(RECORD_FRAME, "record.html?frame=1");
    let bar = make(RECORD_BAR, "record.html");
    area_place(app, &area.rect);
    for window in [frame, bar].into_iter().flatten() {
        let _ = window.show();
    }
    let _ = app.emit_to(RECORD_FRAME, "scap:area", area_view(&area));
    let _ = app.emit_to(RECORD_BAR, "scap:area", area_view(&area));
}

fn area_view(area: &RecordArea) -> Value {
    json!({ "rect": area.rect.view(), "phase": if area.is_recording { "recording" } else { "ready" } })
}

/// the frame around the rectangle and the bar under it (inside its bottom when the screen ends there)
fn area_place(app: &AppHandle, rect: &Rect) {
    let scale = area_scale_at(rect);
    let edge = (AREA_EDGE * scale).round() as i32;
    if let Some(frame) = app.get_webview_window(RECORD_FRAME) {
        let outer = Rect::new(rect.x - edge, rect.y - edge, rect.width + 2 * edge as u32, rect.height + 2 * edge as u32);
        overlay_place(&frame, &outer);
        // the edge alone is the window: what is pressed inside the rectangle reaches the windows under
        // it (Windows); elsewhere the frame lets the pointer pass and is moved by the bar
        #[cfg(windows)]
        {
            if let Ok(handle) = frame.hwnd() {
                capture::window_ring(handle.0 as isize, outer.width, outer.height, edge as u32);
            }
            let _ = frame.set_ignore_cursor_events(false);
        }
        #[cfg(not(windows))]
        let _ = frame.set_ignore_cursor_events(true);
    }
    if let Some(bar) = app.get_webview_window(RECORD_BAR) {
        let screen_list = capture::screen_list().unwrap_or_default();
        let screen = capture::screen_at(&screen_list, rect.x + rect.width as i32 / 2, rect.y + rect.height as i32 / 2).cloned();
        let (bar_width, bar_height) = ((340.0 * scale) as u32, (40.0 * scale) as u32);
        let gap = edge + (4.0 * scale) as i32;
        let bounds = screen.map(|screen| screen.rect).unwrap_or(*rect);
        let below = rect.bottom() + gap;
        let y = if below + bar_height as i32 <= bounds.bottom() { below } else { rect.bottom() - gap - bar_height as i32 };
        let x = rect.x.clamp(bounds.x, (bounds.right() - bar_width as i32).max(bounds.x));
        overlay_place(&bar, &Rect::new(x, y, bar_width, bar_height));
    }
}

/// the area the overlay chose: recorded at once, or (record.startMode ready) left on the screen to be
/// moved and resized until Start
fn area_begin(app: &AppHandle, shell: &Shell, rect: Rect, was_main_hidden: bool) {
    if shell.config()["record.startMode"].as_str() == Some("ready") {
        {
            let mut state = shell.state();
            state.was_main_hidden_for_record = was_main_hidden;
            state.record_area = Some(RecordArea { rect, is_recording: false });
        }
        area_show(app, RecordArea { rect, is_recording: false });
        return;
    }
    record_start(app, shell, rect, was_main_hidden);
}

/// the area given up before it recorded (Cancel of its bar, Escape)
#[tauri::command]
fn record_area_cancel(app: AppHandle) {
    let shell = shell_of(&app);
    let was_hidden = {
        let mut state = shell.state();
        if state.record_area.is_some_and(|area| area.is_recording) {
            return;
        }
        state.record_area = None;
        std::mem::take(&mut state.was_main_hidden_for_record)
    };
    record_windows_close(&app);
    if was_hidden {
        main_show(&app);
    }
}

/// what the frame and the bar show: `{ rect, phase: ready | recording }`, or null
#[tauri::command]
fn record_area_state(shell: tauri::State<'_, Arc<Shell>>) -> Value {
    shell.state().record_area.as_ref().map(area_view).unwrap_or(Value::Null)
}

/// A drag of the area begun on a handle of its frame or bar (`move`, or an edge or a corner: n, ne, e,
/// se, s, sw, w, nw; while it records, moved alone). The window follows the pointer of the system in
/// the pixels of the desktop, across screens of any scaling, until the button is let go
/// (`record_area_drag_end`, or the button seen up).
#[tauri::command]
fn record_area_drag(app: AppHandle, handle: String) {
    let shell = shell_of(&app);
    let Some(area) = shell.state().record_area else { return };
    let Ok(start) = app.cursor_position() else { return };
    let seq = {
        let mut state = shell.state();
        state.area_drag_seq += 1;
        state.area_drag_seq
    };
    std::thread::spawn(move || {
        let desktop = capture::desktop_rect(&capture::screen_list().unwrap_or_default());
        let mut last = area.rect;
        let began = std::time::Instant::now();
        loop {
            if shell.state().area_drag_seq != seq || began.elapsed() > Duration::from_secs(600) {
                break;
            }
            if capture::mouse_left_down() == Some(false) {
                break;
            }
            if let Ok(now) = app.cursor_position() {
                let (dx, dy) = ((now.x - start.x).round() as i32, (now.y - start.y).round() as i32);
                let handle = if area.is_recording { "move" } else { handle.as_str() };
                let rect = area_dragged(&area.rect, handle, dx, dy, &desktop);
                if rect != last {
                    last = rect;
                    area_moved(&app, &shell, rect);
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    });
}

#[tauri::command]
fn record_area_drag_end(shell: tauri::State<'_, Arc<Shell>>) {
    shell.state().area_drag_seq += 1;
}

/// the rectangle as a drag from a handle leaves it: moved, or an edge or a corner pulled; kept on the
/// desktop, at least 32 pixels wide and high
fn area_dragged(rect: &Rect, handle: &str, dx: i32, dy: i32, desktop: &Rect) -> Rect {
    const LEAST: i32 = 32;
    if handle == "move" {
        let x = (rect.x + dx).clamp(desktop.x, (desktop.right() - rect.width as i32).max(desktop.x));
        let y = (rect.y + dy).clamp(desktop.y, (desktop.bottom() - rect.height as i32).max(desktop.y));
        return Rect::new(x, y, rect.width, rect.height);
    }
    let (mut left, mut top, mut right, mut bottom) = (rect.x, rect.y, rect.right(), rect.bottom());
    if handle.contains('w') {
        left = (left + dx).clamp(desktop.x, right - LEAST);
    }
    if handle.contains('e') {
        right = (right + dx).clamp(left + LEAST, desktop.right());
    }
    if handle.contains('n') {
        top = (top + dy).clamp(desktop.y, bottom - LEAST);
    }
    if handle.contains('s') {
        bottom = (bottom + dy).clamp(top + LEAST, desktop.bottom());
    }
    Rect::new(left, top, (right - left) as u32, (bottom - top) as u32)
}

/// the area at another place: its windows follow, and a recording reads there from its next frame
fn area_moved(app: &AppHandle, shell: &Shell, rect: Rect) {
    let is_recording = {
        let mut state = shell.state();
        let Some(area) = state.record_area.as_mut() else { return };
        area.rect = rect;
        area.is_recording
    };
    let rect = if is_recording {
        let state = shell.core.call("record/move", &json!({ "x": rect.x, "y": rect.y }));
        let moved = Rect::of(&state["data"]["rect"]).unwrap_or(rect);
        if let Some(area) = shell.state().record_area.as_mut() {
            area.rect = moved;
        }
        moved
    } else {
        rect
    };
    area_place(app, &rect);
    let view = area_view(&RecordArea { rect, is_recording });
    let _ = app.emit_to(RECORD_FRAME, "scap:area", view.clone());
    let _ = app.emit_to(RECORD_BAR, "scap:area", view);
}

fn record_start(app: &AppHandle, shell: &Shell, rect: Rect, was_main_hidden: bool) {
    let Some(state) = core_ask(app, shell, "record/start", json!({ "rect": rect.view() })) else {
        shell.state().record_area = None;
        record_windows_close(app);
        if was_main_hidden {
            main_show(app);
        }
        return;
    };
    // the rectangle as it is recorded (an mp4 has an even width and height)
    let rect = Rect::of(&state["rect"]).unwrap_or(rect);
    {
        let mut state = shell.state();
        state.was_main_hidden_for_record = was_main_hidden;
        state.record_area = Some(RecordArea { rect, is_recording: true });
    }
    let _ = app.emit_to(MAIN, "scap:record", state.clone());
    area_show(app, RecordArea { rect, is_recording: true });
}

fn record_stop(app: &AppHandle) {
    let shell = shell_of(app);
    shell.state().record_area = None;
    record_windows_close(app);
    let answer = core_ask(app, &shell, "record/stop", json!({}));
    let _ = app.emit_to(MAIN, "scap:record", Value::Null);
    if let Some(answer) = answer {
        session_tell(app, &answer);
        let path = answer["session"]["tabList"].as_array().and_then(|list| list.iter().find(|tab| tab["id"] == answer["id"])).and_then(|tab| tab["record"]["path"].as_str().map(str::to_string));
        notice(app, "success", "Recorded: {path}", path.as_deref());
        main_show(app);
    } else if std::mem::take(&mut shell.state().was_main_hidden_for_record) {
        main_show(app);
    }
}

// ---- the commands of the whole app -----------------------------------------------------------------

/// a command by its name, from a key of the system, the tray, a page (doc/scap_impl_hotkey.md#commands)
fn command_do(app: &AppHandle, api: &str, params: &Value) {
    let shell = shell_of(app);
    match api {
        "capture/region" | "capture/screen" | "capture/window" | "capture/repeat" => capture_ask(app, api),
        "record/toggle" => {
            let area = shell.state().record_area;
            if shell.core.is_recording() {
                record_stop(app);
            } else if let Some(area) = area {
                // the area on the screen, adjusted: Start
                let was_hidden = shell.state().was_main_hidden_for_record;
                record_start(app, &shell, area.rect, was_hidden);
            } else {
                // a screenshot being counted down gives way
                let was_hidden = countdown_take(app, None).is_some_and(|going| going.was_main_hidden);
                overlay_begin(app, "record", was_hidden);
            }
        }
        "record/pause" => {
            if let Some(state) = core_ask(app, &shell, "record/pause", json!({})) {
                let _ = app.emit_to(MAIN, "scap:record", state);
            }
        }
        "window/show" => main_show(app),
        "app/quit" => {
            if shell.core.is_recording() {
                record_stop(app);
            }
            shell.state().is_quitting = true;
            app.exit(0);
        }
        // what acts on what the editor shows is the editor's to run
        _ => {
            // a delay of the tray's menu (capture/delay/5)
            if let Some(seconds) = api.strip_prefix("capture/delay/").and_then(|seconds| seconds.parse().ok()) {
                delay_set(app, seconds);
                return;
            }
            main_show(app);
            let _ = app.emit_to(MAIN, "scap:command", json!({ "api": api, "params": params }));
        }
    }
}

#[tauri::command]
async fn command_run(app: AppHandle, api: String, params: Option<Value>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || command_do(&app, &api, &params.unwrap_or(Value::Null))).await.map_err(|error| error.to_string())
}

// ---- the keys of the whole system ------------------------------------------------------------------

fn code_of(key: &str) -> Option<Code> {
    Some(match key {
        "a" => Code::KeyA, "b" => Code::KeyB, "c" => Code::KeyC, "d" => Code::KeyD, "e" => Code::KeyE, "f" => Code::KeyF, "g" => Code::KeyG, "h" => Code::KeyH, "i" => Code::KeyI,
        "j" => Code::KeyJ, "k" => Code::KeyK, "l" => Code::KeyL, "m" => Code::KeyM, "n" => Code::KeyN, "o" => Code::KeyO, "p" => Code::KeyP, "q" => Code::KeyQ, "r" => Code::KeyR,
        "s" => Code::KeyS, "t" => Code::KeyT, "u" => Code::KeyU, "v" => Code::KeyV, "w" => Code::KeyW, "x" => Code::KeyX, "y" => Code::KeyY, "z" => Code::KeyZ,
        "0" => Code::Digit0, "1" => Code::Digit1, "2" => Code::Digit2, "3" => Code::Digit3, "4" => Code::Digit4, "5" => Code::Digit5, "6" => Code::Digit6, "7" => Code::Digit7, "8" => Code::Digit8, "9" => Code::Digit9,
        "f1" => Code::F1, "f2" => Code::F2, "f3" => Code::F3, "f4" => Code::F4, "f5" => Code::F5, "f6" => Code::F6, "f7" => Code::F7, "f8" => Code::F8, "f9" => Code::F9, "f10" => Code::F10, "f11" => Code::F11, "f12" => Code::F12,
        "f13" => Code::F13, "f14" => Code::F14, "f15" => Code::F15, "f16" => Code::F16, "f17" => Code::F17, "f18" => Code::F18, "f19" => Code::F19, "f20" => Code::F20, "f21" => Code::F21, "f22" => Code::F22, "f23" => Code::F23, "f24" => Code::F24,
        "escape" => Code::Escape, "enter" => Code::Enter, "space" => Code::Space, "tab" => Code::Tab, "backspace" => Code::Backspace, "delete" => Code::Delete, "insert" => Code::Insert,
        "up" => Code::ArrowUp, "down" => Code::ArrowDown, "left" => Code::ArrowLeft, "right" => Code::ArrowRight, "home" => Code::Home, "end" => Code::End, "pageup" => Code::PageUp, "pagedown" => Code::PageDown,
        "`" => Code::Backquote, "-" => Code::Minus, "=" => Code::Equal, "[" => Code::BracketLeft, "]" => Code::BracketRight, "\\" => Code::Backslash, ";" => Code::Semicolon, "'" => Code::Quote,
        "," => Code::Comma, "." => Code::Period, "/" => Code::Slash,
        _ => return None,
    })
}

fn shortcut_of(stroke: &Stroke) -> Option<Shortcut> {
    let mut modifiers = Modifiers::empty();
    if stroke.ctrl {
        modifiers |= Modifiers::CONTROL;
    }
    if stroke.shift {
        modifiers |= Modifiers::SHIFT;
    }
    if stroke.alt {
        modifiers |= Modifiers::ALT;
    }
    if stroke.meta {
        modifiers |= Modifiers::SUPER;
    }
    Some(Shortcut::new(Some(modifiers), code_of(&stroke.key)?))
}

/// the keys of the whole system the keyboard maps ask for, registered with the system; what the
/// system refuses (another program has the key) is kept, and said in the settings
fn hotkey_register(app: &AppHandle) {
    let shell = shell_of(app);
    let _ = app.global_shortcut().unregister_all();
    let mut global_by_id = HashMap::new();
    let mut global_list = Vec::new();
    // a copy started with SCAP_GLOBAL_KEY_OFF (a test instance) takes no key of the system: the keys stay
    // the person's own copy's, even while it is not running
    let is_global_off = std::env::var_os("SCAP_GLOBAL_KEY_OFF").is_some();
    for binding in shell.core.hotkey_global_list() {
        let api = binding.api.clone().unwrap_or_default();
        let outcome = match binding.stroke_list.first().and_then(shortcut_of) {
            _ if is_global_off => Err("not registered: this copy was started with SCAP_GLOBAL_KEY_OFF".to_string()),
            None => Err("the system has no such key".to_string()),
            Some(shortcut) => app.global_shortcut().register(shortcut).map(|_| shortcut.id()).map_err(|error| error.to_string()),
        };
        match outcome {
            Ok(id) => {
                global_by_id.insert(id, (api.clone(), binding.params.clone()));
                global_list.push(json!({ "key": binding.key_text, "api": api, "isRegistered": true, "message": "" }));
            }
            Err(message) => global_list.push(json!({ "key": binding.key_text, "api": api, "isRegistered": false, "message": message })),
        }
    }
    let mut state = shell.state();
    state.global_by_id = global_by_id;
    state.global_list = global_list;
}

#[tauri::command]
fn hotkey_global_state(shell: tauri::State<'_, Arc<Shell>>) -> Vec<Value> {
    shell.state().global_list.clone()
}

// ---- the apis --------------------------------------------------------------------------------------

/// what the window answers itself, before the core is asked: the clipboard
fn shell_call(app: &AppHandle, shell: &Shell, name: &str, param: &Value, bytes: &[u8]) -> Option<Value> {
    let answer = |result: Result<Value, String>| match result {
        Ok(data) => json!({ "code": 0, "message": "", "data": data }),
        Err(message) => json!({ "code": -5, "message": message, "data": null }),
    };
    match name {
        "shell/clipboard/copy" => Some(answer(clipboard_image_set(bytes, param["name"].as_str().unwrap_or("")).map(|_| json!({})))),
        "shell/clipboard/copyText" => Some(answer(clipboard_text_set(bytes).map(|_| json!({})))),
        "shell/clipboard/text" => Some(answer(common_clipboard::text_get().map(|text| json!({ "text": text })).map_err(|error| error.message))),
        "shell/clipboard/paste" => Some(match clipboard_image_get() {
            Ok(png) => shell.core.call_bytes("capture/add", &json!({ "mode": "paste" }), &png),
            Err(message) => answer(Err(message)),
        }),
        _ => {
            let _ = app;
            None
        }
    }
}

fn api_run(app: &AppHandle, name: &str, param: &Value, bytes: &[u8]) -> Value {
    let shell = shell_of(app);
    let answer = shell_call(app, &shell, name, param, bytes).unwrap_or_else(|| shell.core.call_bytes(name, param, bytes));
    if std::env::var_os("SCAP_API_LOG").is_some() {
        eprintln!("api {name} -> {}", answer["code"]);
    }
    // the keys changed: those of the whole system are registered again
    if (name == "hotkey/set" || name == "config/import") && answer["code"] == json!(0) {
        hotkey_register(app);
    }
    // the delay is said in the tray's menu
    if ((name == "config/set" && param["key"] == json!("capture.delaySeconds")) || name == "config/import") && answer["code"] == json!(0) {
        tray_refresh(app);
    }
    answer
}

/// an api called by its name: `{ code, message, data }`. Run apart from the windows
#[tauri::command]
async fn api_call(app: AppHandle, name: String, param: Option<Value>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || api_run(&app, &name, &param.unwrap_or(Value::Null), &[])).await.map_err(|error| format!("the api could not be run: {error}"))
}

/// an api called with bytes: the bytes are the body, its name and its value come in the headers
#[tauri::command]
async fn api_call_bytes(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<Value, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("the bytes of the call are missing".to_string()) };
    let bytes = bytes.clone();
    let header = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok()).map(scap::api::percent_decode).unwrap_or_default();
    let name = header("x-scap-name");
    let param: Value = serde_json::from_str(&header("x-scap-param")).unwrap_or(Value::Null);
    tauri::async_runtime::spawn_blocking(move || api_run(&app, &name, &param, &bytes)).await.map_err(|error| format!("the api could not be run: {error}"))
}

// ---- the files of the core, read by the pages (scap:) ------------------------------------------------

fn file_respond(core: &Api, request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let respond = |status: u16, content_type: &str, body: Vec<u8>| {
        tauri::http::Response::builder().status(status).header("Content-Type", content_type).header("Access-Control-Allow-Origin", "*").header("Accept-Ranges", "bytes").body(body).unwrap_or_default()
    };
    let path = scap::api::percent_decode(request.uri().path());
    let Some(place) = path.trim_start_matches('/').strip_prefix("file/") else { return respond(404, "text/plain", Vec::new()) };
    match core.file_get(place) {
        Err(error) => respond(404, "text/plain; charset=utf-8", error.message.into_bytes()),
        Ok(FileGot::Bytes(content_type, bytes)) => respond(200, &content_type, bytes.to_vec()),
        Ok(FileGot::Path(content_type, file)) => {
            // a part of a file asked for (a video played from its middle, sought in): bytes=from-to. Only
            // that part is read, and a part asked for to the end is given a piece at a time, so a long video
            // is never read whole to be played
            let asked = request.headers().get("Range").and_then(|value| value.to_str().ok()).and_then(|value| value.strip_prefix("bytes=")).and_then(|value| value.split_once('-'));
            let Some((from, to)) = asked else {
                return match std::fs::read(&file) {
                    Ok(bytes) => respond(200, &content_type, bytes),
                    Err(_) => respond(404, "text/plain", Vec::new()),
                };
            };
            let Ok(mut handle) = std::fs::File::open(&file) else { return respond(404, "text/plain", Vec::new()) };
            let length = handle.metadata().map(|meta| meta.len()).unwrap_or(0);
            const PIECE: u64 = 4 << 20;
            let from: u64 = from.parse().unwrap_or(0);
            let to: u64 = if to.is_empty() { (from + PIECE - 1).min(length.saturating_sub(1)) } else { to.parse::<u64>().unwrap_or(0).min(length.saturating_sub(1)) };
            if from > to || from >= length {
                return tauri::http::Response::builder().status(416).header("Content-Range", format!("bytes */{length}")).header("Access-Control-Allow-Origin", "*").body(Vec::new()).unwrap_or_default();
            }
            let mut bytes = vec![0u8; (to - from + 1) as usize];
            use std::io::{Read, Seek, SeekFrom};
            if handle.seek(SeekFrom::Start(from)).and_then(|_| handle.read_exact(&mut bytes)).is_err() {
                return respond(404, "text/plain", Vec::new());
            }
            tauri::http::Response::builder()
                .status(206)
                .header("Content-Type", content_type.as_str())
                .header("Access-Control-Allow-Origin", "*")
                .header("Accept-Ranges", "bytes")
                .header("Content-Range", format!("bytes {from}-{to}/{length}"))
                .body(bytes)
                .unwrap_or_default()
        }
    }
}

// ---- the tray --------------------------------------------------------------------------------------

const TRAY_ENTRY_LIST: [(&str, &str); 7] = [
    ("capture/region", "Capture a rectangle"),
    ("capture/screen", "Capture the screen"),
    ("capture/window", "Capture the window in front"),
    ("record/toggle", "Record a rectangle / stop recording"),
    ("window/show", "Show the editor"),
    ("settings/open", "Settings…"),
    ("app/quit", "Quit"),
];

/// the menu of the tray: the commands of the whole app, each in the words given for it (else English)
fn tray_menu(app: &AppHandle, word_by_api: &HashMap<String, String>) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for (api, word) in TRAY_ENTRY_LIST {
        if api == "record/toggle" {
            menu.append(&tray_delay_menu(app, word_by_api)?)?;
        }
        if api == "window/show" || api == "app/quit" {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        menu.append(&MenuItem::with_id(app, api, word_by_api.get(api).map(String::as_str).unwrap_or(word), true, None::<&str>)?)?;
    }
    Ok(menu)
}

/// the delay before a screenshot, the one set marked: none, those offered, one typed (in the editor)
fn tray_delay_menu(app: &AppHandle, word_by_api: &HashMap<String, String>) -> tauri::Result<Submenu<tauri::Wry>> {
    let seconds = delay_seconds(&shell_of(app));
    let word = |key: &str, english: &str, seconds: f64| word_by_api.get(key).map(String::as_str).unwrap_or(english).replace("{seconds}", &seconds.to_string());
    let menu = Submenu::with_id(app, "delay", word("delay", "Delay", 0.0), true)?;
    let mut is_offered = false;
    for one in std::iter::once(0).chain(scap::config::DELAY_LIST.iter().copied()) {
        let is_set = seconds == f64::from(one);
        is_offered |= is_set;
        let text = if one == 0 { word("delay/none", "No delay", 0.0) } else { word("delay/after", "After {seconds} s", f64::from(one)) };
        menu.append(&CheckMenuItem::with_id(app, format!("capture/delay/{one}"), text, true, is_set, None::<&str>)?)?;
    }
    let text = if is_offered { word("delay/custom", "Custom delay…", 0.0) } else { word("delay/customSet", "Custom delay ({seconds} s)…", seconds) };
    menu.append(&CheckMenuItem::with_id(app, "capture/delay", text, true, !is_offered, None::<&str>)?)?;
    Ok(menu)
}

/// the menu of the tray made again: its words or the delay it marks changed
fn tray_refresh(app: &AppHandle) {
    let word_by_api = shell_of(app).state().tray_word_by_api.clone();
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app, &word_by_api)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// the page says the words of the tray in its language (the editor knows the language, the window does not)
#[tauri::command]
fn tray_words_set(app: AppHandle, word_by_api: HashMap<String, String>) {
    shell_of(&app).state().tray_word_by_api = word_by_api;
    tray_refresh(&app);
}

/// the icon of the tray as the system knows it, kept for the next start: a process ended by force (killed,
/// crashed) leaves its icon in the tray, a second one beside the next start's
#[cfg(windows)]
const TRAY_FILE: &str = "tray-icon.json";
/// the numbers an icon of the app may have (the tray-icon crate counts them, and does not say which it gave)
#[cfg(windows)]
const TRAY_ICON_NUMBER_MAX: u32 = 8;

/// the icon the last process left, when it did not end by itself
#[cfg(windows)]
fn tray_left_remove(app: &AppHandle) {
    let file = shell_of(app).core.data_dir().join(TRAY_FILE);
    let kept = std::fs::read(&file).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
    if let Some(window) = kept.as_ref().and_then(|kept| kept["window"].as_i64()) {
        common_system::tray_icon_left_remove(window as isize, TRAY_ICON_NUMBER_MAX);
    }
}

#[cfg(windows)]
fn tray_keep(app: &AppHandle) {
    if let Some(Ok(window)) = app.tray_by_id("main").map(|tray| tray.with_inner_tray_icon(|icon| icon.window_handle() as isize)) {
        let _ = std::fs::write(shell_of(app).core.data_dir().join(TRAY_FILE), json!({ "window": window as i64 }).to_string());
    }
}

/// the icon asked for again until the tray shows it: Explorer, when it is busy, refuses one, and the tray-icon crate
/// asks once. Asking for an icon that is there changes nothing
#[cfg(windows)]
fn tray_see_to(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        for second in [1, 2, 4, 8, 15, 30, 60, 120] {
            std::thread::sleep(Duration::from_secs(second));
            let Some(tray) = app.tray_by_id("main") else { return };
            if matches!(tray.rect(), Ok(Some(_))) {
                return;
            }
            let _ = tray.set_visible(true);
        }
    });
}

fn tray_make(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(windows)]
    tray_left_remove(app);
    let menu = tray_menu(app, &HashMap::new())?;
    let mut tray = TrayIconBuilder::with_id("main").tooltip("Screen Capture").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| {
        let (app, api) = (app.clone(), event.id().as_ref().to_string());
        // the menu is closed before the screen is read
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(180));
            command_do(&app, &api, &Value::Null);
        });
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            main_show(tray.app_handle());
        }
    })
    .build(app)?;
    #[cfg(windows)]
    {
        tray_keep(app);
        tray_see_to(app);
    }
    Ok(())
}

/// the copy running told what this one was started with (--quit), and this one ended; with no copy running there
/// is nothing to quit, and nothing is made
fn quit_ask() {
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .setup(|app| {
            app.handle().exit(0);
            Ok(())
        })
        .build(context_make());
    if let Ok(app) = built {
        app.run(|_, _| {});
    }
}

/// the one place making it: made twice, its parts are in the program twice
fn context_make() -> tauri::Context {
    tauri::generate_context!()
}

fn main() {
    // started again by the app itself (its data moved): the old process ends first
    let arg_list: Vec<String> = std::env::args().collect();
    if let Some(pid) = arg_list.iter().position(|arg| arg == "--after").and_then(|at| arg_list.get(at + 1)).and_then(|pid| pid.parse::<u32>().ok()) {
        scap::process::process_wait(pid, Duration::from_secs(15));
    }
    // --quit: the copy running is asked to quit, as Quit of its tray does (a delivery replacing its file), before
    // anything of the data is read. A quit, never a kill: a process killed leaves its icon in the tray until the
    // pointer passes over it
    if arg_list.iter().any(|arg| arg == "--quit") && std::env::var_os("SCAP_DATA_DIR").is_none() {
        quit_ask();
        return;
    }
    let (data_dir, location) = data_location();
    // the data of a folder left, removed now that nothing reads it
    for left in scap::data_dir::pending_take(&location.default_dir) {
        if left != data_dir {
            let _ = scap::data_dir::workspace_remove(&left, &location.default_dir);
        }
    }
    let core = match Api::open(&data_dir) {
        Ok(core) => Arc::new(core),
        Err(error) => {
            eprintln!("Screen Capture could not open its data folder {}: {}", data_dir.display(), error.message);
            std::process::exit(1);
        }
    };
    core.location_set(location);
    let shell = Arc::new(Shell { core, state: Mutex::new(State::default()) });
    // started hidden (--hidden: when it starts with the system), the app is its tray and its keys
    let is_hidden = std::env::args().any(|arg| arg == "--hidden");
    let builder = tauri::Builder::default();
    // one copy of the app a data folder: a second start shows the editor of the first. A copy given a
    // data folder of its own (SCAP_DATA_DIR: a test, a second workspace) runs beside it
    let builder = if std::env::var_os("SCAP_DATA_DIR").is_none() {
        builder.plugin(tauri_plugin_single_instance::init(|app, arg_list, _dir| {
            if arg_list.iter().any(|arg| arg == "--quit") { command_do(app, "app/quit", &Value::Null) } else { main_show(app) }
        }))
    } else {
        builder
    };
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let found = shell_of(app).state().global_by_id.get(&shortcut.id()).cloned();
                    if let Some((api, params)) = found {
                        let app = app.clone();
                        std::thread::spawn(move || command_do(&app, &api, &params));
                    }
                })
                .build(),
        )
        .manage(shell)
        .register_uri_scheme_protocol("scap", |context, request| file_respond(&shell_of(context.app_handle()).core, &request))
        .invoke_handler(tauri::generate_handler![api_call, api_call_bytes, command_run, overlay_loaded, overlay_ready, overlay_done, overlay_cancel, countdown_state, countdown_end, hotkey_global_state, tray_words_set, data_change, record_area_cancel, record_area_state, record_area_drag, record_area_drag_end])
        .setup(move |app| {
            let handle = app.handle().clone();
            main_make(&handle, !is_hidden)?;
            tray_make(&handle)?;
            hotkey_register(&handle);
            overlay_warm(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != MAIN {
                return;
            }
            // files dragged over the editor and let go there: the page opens each as a tab (capture/open),
            // as File › Open does, and marks the editor while they are over it
            if let WindowEvent::DragDrop(drop) = event {
                let payload = match drop {
                    tauri::DragDropEvent::Enter { paths, .. } => json!({ "state": "over", "count": paths.len() }),
                    tauri::DragDropEvent::Over { .. } => return,
                    tauri::DragDropEvent::Drop { paths, .. } => json!({ "state": "drop", "pathList": paths.iter().map(|path| path.to_string_lossy().to_string()).collect::<Vec<String>>() }),
                    _ => json!({ "state": "leave" }),
                };
                let _ = window.app_handle().emit_to(MAIN, "scap:drop", payload);
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let shell = shell_of(window.app_handle());
                // closed, the app stays in the tray: its keys go on answering
                if !shell.state().is_quitting && shell.config()["window.isCloseToTray"].as_bool().unwrap_or(true) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(context_make())
        .expect("the windows of Screen Capture could not be opened")
        .run(|app, event| {
            // the editor closed for good (not kept in the tray): the app ends with it
            if let tauri::RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } = &event {
                if label == MAIN && !shell_of(app).state().is_quitting {
                    app.exit(0);
                }
            }
        });
}

// the clipboard itself: it replaces what the clipboard of the session holds, so it is run by name
// (cargo test -- --ignored), on Windows, in a session of its own (over SSH)
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "replaces what the clipboard holds"]
    fn an_image_copied_has_the_name_of_its_tab_and_nothing_else_its_file_keeps() {
        let rgba: Vec<u8> = (0..40 * 20u32).flat_map(|at| [(at % 250) as u8, 80, 160, 255]).collect();
        let frame = capture::Frame::from_rgba(40, 20, rgba);
        // a file keeping a drawing to be edited again
        let file = common_png_text::png_text_put(&scap::image_ops::png_encode(&frame, true).unwrap(), "application/vnd.example+json", "{ }").unwrap();
        clipboard_image_set(&file, "20261219_21090000+09").unwrap();
        let mut png = Vec::new();
        {
            let _open = clipboard_win::Clipboard::new_attempts(10).unwrap();
            clipboard_win::raw::get_vec(clipboard_win::raw::register_format("PNG").unwrap().get(), &mut png).unwrap();
        }
        assert_eq!(common_png_text::png_text_of(&png, common_clipboard::TITLE_KEYWORD).unwrap().as_deref(), Some("20261219_21090000+09"));
        assert!(common_png_text::png_text_of(&png, "application/vnd.example+json").unwrap().is_none());
        assert_eq!(scap::image_ops::decode(&png).unwrap().rgba(), frame.rgba());
        // pasted into the program again: the same pixels
        assert_eq!(scap::image_ops::decode(&clipboard_image_get().unwrap()).unwrap().rgba(), frame.rgba());
    }
}
