//! The windows of Screen Capture (doc/scap_impl_window.md) over its core (the crate scap). They add
//! no logic of what a capture is: the pages call the apis of the core by their names through one
//! command (`api_call`, `api_call_bytes`), and read its files by one address (`scap:`). What is the
//! window's own is what only a window can do:
//!
//! ```text
//! the editor            `main`: the page index.html; closed, it stays in the tray
//! choosing a rectangle  `overlay-{screen}`: one borderless window a screen, as large as it, showing
//!                       the screen as it was when the capture was asked for (overlay.html)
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
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const MAIN: &str = "main";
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

#[derive(Default)]
struct State {
    overlay: Option<OverlayJob>,
    /// the overlay windows whose page is ready to be told
    overlay_loaded: Vec<String>,
    /// what an overlay window is told once its page is ready
    overlay_pending: HashMap<String, Value>,
    /// the keys of the system as they were registered: id of the shortcut -> (api, params)
    global_by_id: HashMap<u32, (String, Value)>,
    /// `[{ key, api, isRegistered, message }]`: what the settings show
    global_list: Vec<Value>,
    is_quitting: bool,
    /// the editor was in sight when a recording began, and comes back when it ends
    was_main_hidden_for_record: bool,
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

/// where the app keeps its data: SCAP_DATA_DIR; else, developed, `data-dev` of the repository;
/// delivered, the folder `data` beside the folder of the executable (a delivery replaces that folder
/// and never the data)
fn data_dir() -> PathBuf {
    if let Some(said) = std::env::var_os("SCAP_DATA_DIR") {
        return PathBuf::from(said);
    }
    if cfg!(debug_assertions) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("data-dev");
    }
    let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    exe_dir.parent().map(PathBuf::from).unwrap_or(exe_dir).join("data")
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

fn clipboard_image_set(png: &[u8]) -> Result<(), String> {
    let frame = scap::image_ops::decode(png).map_err(|error| error.message)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|error| format!("the clipboard could not be opened: {error}"))?;
    clipboard
        .set_image(arboard::ImageData { width: frame.width as usize, height: frame.height as usize, bytes: frame.rgba().into() })
        .map_err(|error| format!("the image could not be put on the clipboard: {error}"))
}

/// a text put on the clipboard: the shapes copied from an image, as the page writes them
fn clipboard_text_set(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the text is not UTF-8".to_string())?;
    let mut clipboard = arboard::Clipboard::new().map_err(|error| format!("the clipboard could not be opened: {error}"))?;
    clipboard.set_text(text).map_err(|error| format!("the text could not be put on the clipboard: {error}"))
}

/// the text on the clipboard: empty when it holds none
fn clipboard_text_get() -> Result<String, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| format!("the clipboard could not be opened: {error}"))?;
    Ok(clipboard.get_text().unwrap_or_default())
}

fn clipboard_image_get() -> Result<Vec<u8>, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| format!("the clipboard could not be opened: {error}"))?;
    let image = clipboard.get_image().map_err(|_| "The clipboard holds no image.".to_string())?;
    let frame = capture::Frame::from_rgba(image.width as u32, image.height as u32, image.bytes.into_owned());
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
            Ok(FileGot::Path(_, file)) => std::fs::read(file).map_err(|error| error.to_string()).and_then(|png| clipboard_image_set(&png)),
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

/// the screen, the window in front, or the last rectangle again: read at once, no rectangle to choose
fn capture_direct(app: &AppHandle, mode: &str) {
    let shell = shell_of(app);
    if shell.state().overlay.is_some() {
        return;
    }
    let was_main_hidden = main_hide_for_capture(app, &shell);
    match core_ask(app, &shell, "capture/take", json!({ "mode": mode })) {
        Some(answer) => capture_after(app, &shell, &answer, was_main_hidden),
        None => {
            if was_main_hidden {
                main_show(app);
            }
        }
    }
}

// ---- choosing a rectangle --------------------------------------------------------------------------

fn overlay_label(screen_id: &str) -> String {
    format!("overlay-{screen_id}")
}

/// the window of a screen over the whole of it, in the pixels of the screen
fn overlay_place(window: &WebviewWindow, rect: &Rect) {
    let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
    let _ = window.set_size(PhysicalSize::new(rect.width, rect.height));
    // moved onto a screen of another scaling, the system may give it another size: said once more
    let fits = window.outer_size().is_ok_and(|size| size.width == rect.width && size.height == rect.height) && window.outer_position().is_ok_and(|position| position.x == rect.x && position.y == rect.y);
    if !fits {
        let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = window.set_size(PhysicalSize::new(rect.width, rect.height));
    }
}

fn overlay_ensure(app: &AppHandle, screen_id: &str, rect: &Rect) -> tauri::Result<WebviewWindow> {
    let label = overlay_label(screen_id);
    let window = match app.get_webview_window(&label) {
        Some(window) => window,
        None => WebviewWindowBuilder::new(app, &label, WebviewUrl::App(format!("overlay.html?screen={screen_id}").into()))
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

/// the windows of the screens made before they are needed: a key answers at once
fn overlay_warm(app: &AppHandle) {
    if let Ok(screen_list) = capture::screen_list() {
        for screen in screen_list {
            let _ = overlay_ensure(app, &screen.id, &screen.rect);
        }
    }
}

fn overlay_end(app: &AppHandle) {
    let _ = app.emit("scap:overlay", json!({ "kind": "end" }));
    for (label, window) in app.webview_windows() {
        if label.starts_with("overlay-") {
            let _ = window.hide();
        }
    }
}

/// every screen frozen and shown over itself, for a rectangle to be chosen (mode: capture | record)
fn overlay_begin(app: &AppHandle, mode: &str) {
    let shell = shell_of(app);
    if shell.state().overlay.is_some() {
        return;
    }
    let was_main_hidden = main_hide_for_capture(app, &shell);
    let Some(frozen) = core_ask(app, &shell, "frozen/take", json!({})) else {
        if was_main_hidden {
            main_show(app);
        }
        return;
    };
    let token = frozen["token"].as_str().unwrap_or("").to_string();
    shell.state().overlay = Some(OverlayJob { token: token.clone(), mode: mode.to_string(), was_main_hidden });
    for screen in frozen["screenList"].as_array().into_iter().flatten() {
        let (Some(screen_id), Ok(rect)) = (screen["id"].as_str(), Rect::of(&screen["rect"])) else { continue };
        if overlay_ensure(app, screen_id, &rect).is_err() {
            continue;
        }
        let label = overlay_label(screen_id);
        let payload = json!({ "token": token, "mode": mode, "screen": screen, "file": screen["file"] });
        let is_loaded = shell.state().overlay_loaded.contains(&label);
        if is_loaded {
            let _ = app.emit_to(label.as_str(), "scap:overlay", payload);
        } else {
            shell.state().overlay_pending.insert(label, payload);
        }
    }
}

/// the page of an overlay window is ready to be told what to show
#[tauri::command]
fn overlay_loaded(window: WebviewWindow, shell: tauri::State<'_, Arc<Shell>>) {
    let label = window.label().to_string();
    let pending = {
        let mut state = shell.state();
        if !state.overlay_loaded.contains(&label) {
            state.overlay_loaded.push(label.clone());
        }
        state.overlay_pending.remove(&label)
    };
    if let Some(payload) = pending {
        let _ = window.emit_to(label.as_str(), "scap:overlay", payload);
    }
}

/// an overlay window has drawn its screen: shown now, so the screen never flashes
#[tauri::command]
fn overlay_ready(window: WebviewWindow, shell: tauri::State<'_, Arc<Shell>>, token: String) {
    if !shell.state().overlay.as_ref().is_some_and(|job| job.token == token) {
        return;
    }
    let _ = window.show();
    let _ = window.set_always_on_top(true);
    // the keys go to the window under the pointer
    let (x, y) = capture::pointer_position();
    let is_under_pointer = match (window.outer_position(), window.outer_size()) {
        (Ok(position), Ok(size)) => Rect::new(position.x, position.y, size.width, size.height).contains(x, y),
        _ => true,
    };
    if is_under_pointer {
        let _ = window.set_focus();
    }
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

/// a rectangle was chosen on a screen (in the pixels of that screen)
#[tauri::command]
async fn overlay_done(app: AppHandle, token: String, screen_id: String, rect: Value) -> Result<(), String> {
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
            // the rectangle on the desktop: the screen's own place added
            let screen = capture::screen_list().ok().and_then(|list| list.into_iter().find(|screen| screen.id == screen_id));
            shell.core.call("frozen/drop", &json!({ "token": job.token }));
            let Some((screen, inside)) = screen.zip(Rect::of(&rect).ok()) else { return };
            // the overlay is off the screen before the first frame is read
            std::thread::sleep(Duration::from_millis(120));
            record_start(&app, &shell, Rect::new(screen.rect.x + inside.x, screen.rect.y + inside.y, inside.width, inside.height), job.was_main_hidden);
            return;
        }
        match core_ask(&app, &shell, "frozen/crop", json!({ "token": job.token, "screenId": screen_id, "rect": rect })) {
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

fn record_start(app: &AppHandle, shell: &Shell, rect: Rect, was_main_hidden: bool) {
    let Some(state) = core_ask(app, shell, "record/start", json!({ "rect": rect.view() })) else {
        if was_main_hidden {
            main_show(app);
        }
        return;
    };
    shell.state().was_main_hidden_for_record = was_main_hidden;
    let _ = app.emit_to(MAIN, "scap:record", state.clone());
    // the rectangle as it is recorded (an mp4 has an even width and height)
    let rect = Rect::of(&state["rect"]).unwrap_or(rect);
    record_windows_close(app);
    // a line around the rectangle, outside it; the pointer passes through it
    let line = 2;
    if let Ok(frame) = WebviewWindowBuilder::new(app, RECORD_FRAME, WebviewUrl::App("record.html?frame=1".into()))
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
    {
        window_plain(&frame);
        let _ = frame.set_ignore_cursor_events(true);
        overlay_place(&frame, &Rect::new(rect.x - line, rect.y - line, rect.width + 2 * line as u32, rect.height + 2 * line as u32));
        let _ = frame.show();
    }
    // the bar under the rectangle, or inside its bottom when the screen ends there
    let screen_list = capture::screen_list().unwrap_or_default();
    let screen = capture::screen_at(&screen_list, rect.x + rect.width as i32 / 2, rect.y + rect.height as i32 / 2).cloned();
    let scale = screen.as_ref().map(|screen| screen.scale).unwrap_or(1.0);
    let (bar_width, bar_height) = ((300.0 * scale) as u32, (40.0 * scale) as u32);
    let gap = (8.0 * scale) as i32;
    let bounds = screen.map(|screen| screen.rect).unwrap_or(rect);
    let below = rect.bottom() + gap;
    let y = if below + bar_height as i32 <= bounds.bottom() { below } else { rect.bottom() - gap - bar_height as i32 };
    let x = rect.x.clamp(bounds.x, (bounds.right() - bar_width as i32).max(bounds.x));
    if let Ok(bar) = WebviewWindowBuilder::new(app, RECORD_BAR, WebviewUrl::App("record.html".into()))
        .title("Screen Capture: recording")
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .content_protected(true)
        .build()
    {
        window_plain(&bar);
        overlay_place(&bar, &Rect::new(x, y, bar_width, bar_height));
        let _ = bar.show();
    }
}

fn record_stop(app: &AppHandle) {
    let shell = shell_of(app);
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
        "capture/region" => {
            if !shell.core.is_recording() {
                overlay_begin(app, "capture");
            }
        }
        "capture/screen" => capture_direct(app, "screen"),
        "capture/window" => capture_direct(app, "window"),
        "capture/repeat" => capture_direct(app, "repeat"),
        "record/toggle" => {
            if shell.core.is_recording() {
                record_stop(app);
            } else {
                overlay_begin(app, "record");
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
fn shell_call(app: &AppHandle, shell: &Shell, name: &str, bytes: &[u8]) -> Option<Value> {
    let answer = |result: Result<Value, String>| match result {
        Ok(data) => json!({ "code": 0, "message": "", "data": data }),
        Err(message) => json!({ "code": -5, "message": message, "data": null }),
    };
    match name {
        "shell/clipboard/copy" => Some(answer(clipboard_image_set(bytes).map(|_| json!({})))),
        "shell/clipboard/copyText" => Some(answer(clipboard_text_set(bytes).map(|_| json!({})))),
        "shell/clipboard/text" => Some(answer(clipboard_text_get().map(|text| json!({ "text": text })))),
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
    let answer = shell_call(app, &shell, name, bytes).unwrap_or_else(|| shell.core.call_bytes(name, param, bytes));
    if std::env::var_os("SCAP_API_LOG").is_some() {
        eprintln!("api {name} -> {}", answer["code"]);
    }
    // the keys changed: those of the whole system are registered again
    if (name == "hotkey/set" || name == "config/import") && answer["code"] == json!(0) {
        hotkey_register(app);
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
            let Ok(bytes) = std::fs::read(&file) else { return respond(404, "text/plain", Vec::new()) };
            // a part of a file asked for (a video played from its middle): bytes=from-to
            let range = request.headers().get("Range").and_then(|value| value.to_str().ok()).and_then(|value| value.strip_prefix("bytes=")).and_then(|value| value.split_once('-')).and_then(|(from, to)| {
                let from: usize = from.parse().ok()?;
                let to: usize = if to.is_empty() { bytes.len().saturating_sub(1) } else { to.parse().ok()? };
                (from <= to && from < bytes.len()).then_some((from, to.min(bytes.len() - 1)))
            });
            match range {
                Some((from, to)) => tauri::http::Response::builder()
                    .status(206)
                    .header("Content-Type", content_type.as_str())
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Accept-Ranges", "bytes")
                    .header("Content-Range", format!("bytes {from}-{to}/{}", bytes.len()))
                    .body(bytes[from..=to].to_vec())
                    .unwrap_or_default(),
                None => respond(200, &content_type, bytes),
            }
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
        if api == "window/show" || api == "app/quit" {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        menu.append(&MenuItem::with_id(app, api, word_by_api.get(api).map(String::as_str).unwrap_or(word), true, None::<&str>)?)?;
    }
    Ok(menu)
}

/// the page says the words of the tray in its language (the editor knows the language, the window does not)
#[tauri::command]
fn tray_words_set(app: AppHandle, word_by_api: HashMap<String, String>) -> Result<(), String> {
    let menu = tray_menu(&app, &word_by_api).map_err(|error| error.to_string())?;
    if let Some(tray) = app.tray_by_id("main") {
        tray.set_menu(Some(menu)).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn tray_make(app: &AppHandle) -> tauri::Result<()> {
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
    Ok(())
}

fn main() {
    let core = match Api::open(&data_dir()) {
        Ok(core) => Arc::new(core),
        Err(error) => {
            eprintln!("Screen Capture could not open its data folder {}: {}", data_dir().display(), error.message);
            std::process::exit(1);
        }
    };
    let shell = Arc::new(Shell { core, state: Mutex::new(State::default()) });
    // started hidden (--hidden: when it starts with the system), the app is its tray and its keys
    let is_hidden = std::env::args().any(|arg| arg == "--hidden");
    // --quit: the copy running is asked to quit, as Quit of its tray does (a delivery replacing its file).
    // A quit, never a kill: a process killed leaves its icon in the tray until the pointer passes over it
    let is_quit = std::env::args().any(|arg| arg == "--quit");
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
        .invoke_handler(tauri::generate_handler![api_call, api_call_bytes, command_run, overlay_loaded, overlay_ready, overlay_done, overlay_cancel, hotkey_global_state, tray_words_set])
        .setup(move |app| {
            let handle = app.handle().clone();
            // --quit with no copy running: nothing to quit, nothing made
            if is_quit {
                handle.exit(0);
                return Ok(());
            }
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
            if let WindowEvent::CloseRequested { api, .. } = event {
                let shell = shell_of(window.app_handle());
                // closed, the app stays in the tray: its keys go on answering
                if !shell.state().is_quitting && shell.config()["window.isCloseToTray"].as_bool().unwrap_or(true) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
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
