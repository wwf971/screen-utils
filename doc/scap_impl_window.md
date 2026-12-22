<!-- The windows of Screen Capture (Tauri): the editor, the frozen screens, the windows of a recording, the tray, the keys of the system, the clipboard, the files of the core, the data folder. Parent document: scap_impl.md -->

# The windows

`app/src-tauri/src/main.rs`. The windows add no logic of what a capture is: the pages call the apis of the core by their names through one command, and read its files by one address. What is the window's own is what only a window can do.

| what | |
| --- | --- |
| `api_call { name, param }`, `api_call_bytes` (the bytes are the body, the name and the value come in headers) | an api of the core, run apart from the windows. Four names are answered by the window before the core is asked: `shell/clipboard/copy` (`{ name }`, bytes: a PNG put on the clipboard, the name of its tab its title), `shell/clipboard/paste` (an image of the clipboard made a tab), `shell/clipboard/copyText` (bytes: a text, UTF-8, put on the clipboard: the shapes copied), `shell/clipboard/text` (`{ text }`: what the clipboard holds as a text, empty when none). After `hotkey/set` and `config/import` the keys of the system are registered again |
| `scap:` (`http://scap.localhost/` on Windows) | the files of the core (`file/{place}`), a part of a file when a part is asked (a video played or sought from its middle: only that part is read, an open-ended part given 4 MiB at a time, so a long video is never read whole), readable by a canvas of the pages (`Access-Control-Allow-Origin`) |
| `command_run { api, params }` | a command of the whole app ([scap_impl_hotkey.md](scap_impl_hotkey.md#commands)): from a page, the tray, a key of the system |
| `scap:session`, `scap:record`, `scap:notice`, `scap:command`, `scap:config` | what the window tells the editor: the session after a capture, the config after a setting changed in the tray, the state of a recording, something to say, a command to run |

## The editor's window

`main`: the system's own title bar. **Closed, the app stays in the tray** (`window.isCloseToTray`) and its keys go on answering; *Quit* (the menu *File*, the tray) ends it. A second start of the app shows the editor of the first (single instance); a copy given a data folder of its own (`SCAP_DATA_DIR`: a test instance, a second workspace) runs beside it, its keys of the whole system refused while the first holds them. Started with `--hidden`, the app is its tray and its keys alone. **Started with `--quit`, it asks the copy running to quit** (the second start hands its arguments to the first, which runs `app/quit`: a recording going is stopped and kept, the icon of the tray removed), and starts nothing when none runs: the delivery replaces the exe so ([scap_impl_build.md](scap_impl_build.md#delivering)). **The app ends by quitting, never by being killed**: Tauri takes its icon out of the tray as it quits (`cleanup_before_exit`), and a process killed cannot, its icon left there until the pointer passes over it.

**Files dropped on the editor** are Tauri's (`WindowEvent::DragDrop`, the drop of files on a webview being the window's): held over it, the page is told `scap:drop { state: over }` and marks where they will open; let go, `{ state: drop, pathList }`, and the page opens each by `capture/open` as *File › Open* does; gone away, `{ state: leave }`. In a browser (`scap serve`) the page takes the same events as events of the page (`window.dispatchEvent(new CustomEvent('scap:drop', { detail }))`), as the tests do.

## A capture

```text
a key, the tray, a button ──► command_do("capture/region")
  the editor in sight, and a person wants it hidden?   ──► hidden (at once: window_plain), a moment waited
  frozen/take                                          ──► every screen read and held
  one window over every screen (overlay), placed over the rectangle holding them, told what to show
  its page has drawn the screens (overlay_ready)       ──► shown, and given the keys
  a rectangle let go (overlay_done)                    ──► the window hidden; frozen/crop: a capture, a tab
  what follows (capture_after)                         ──► the editor told; copied, saved at once, the editor shown,
                                                           each when a person set so
```

- **One window over every screen, so a rectangle is dragged across screens** (since 2026-12-16; it was a window a screen, and a drag stayed on the screen it began on): the rectangle holding every screen, in the pixels of the desktop. Its scaling is that of the screen holding the most of it; the page works in physical pixels whatever it is (a point of the pointer times the window's scaling), and measures what stands beside the pointer in the points of the screen under it.
- **The window is made when the app starts** (`overlay_warm`), hidden, its page loaded: a key answers at once. It is placed again at each capture (screens added, moved or taken away since); a page not ready yet is told once it is (`overlay_loaded`).
- **It is placed in the pixels of the desktop** (`overlay_place`), and placed again (up to three times) while the system gives it another size: moved over screens of other scalings, a window is resized to its new scaling.
- The screen, the window in front and the last rectangle again are read at once, with no rectangle to choose (`capture_direct`).
- No capture starts while one is being chosen, nor while a recording goes.

<a id="a-screenshot-after-a-delay"></a>

## A screenshot after a delay

`capture.delaySeconds` above 0: every screenshot waits so long, whoever asked for it (a key, the tray, a button) and whatever it takes (`capture_ask`); a recording does not wait. At 0 it is taken at once, as above.

```text
capture_ask("capture/screen")
  the editor hidden from the start (when a person wants it so)
  the window countdown, at the bottom right of the screen the pointer is on: how long is left, Now, Cancel
  its end, or Now          ──► the window closed, a moment waited, the screenshot taken (capture_run)
  the command given again  ──► the same, at once
  Cancel                   ──► nothing taken, the editor back where it was
  record/toggle            ──► the countdown gives way to the recording's rectangle
```

- **The screens are read, or frozen for a rectangle, at the end of the delay**: what was opened meanwhile (a menu, a tooltip) is in the picture.
- **The countdown never takes the focus**, or the menu opened for the picture would close: its window cannot be activated (`focusable(false)`), and it is shown by `window_show_behind_focus`, since Tauri's `show` takes the focus. It is made for each countdown and closed at its end, and is kept out of what is read of the screen (`content_protected`).
- The delay is a setting, so it stays until changed. It is seen before a screenshot is asked for: on the toolbar's button, and ticked in the menus. **The tray's menu offers it too** (*Delay*); the menu is made again whenever the delay changes (`tray_refresh`), and the editor is told a delay chosen there (`scap:config`). *Custom delay…* opens the editor's dialog.

## A recording

`record/toggle`: a rectangle is chosen as for a capture (the frozen screens let go). **The area** (`RecordArea { rect, isRecording }`) is then two windows: `record-frame`, the rectangle and an edge of 10 page pixels around it, with the line just outside the rectangle; `record-bar`, under the rectangle (inside its bottom when the screen ends there). Both are kept out of what is read of the screen (`content_protected`), so neither is in the video.

- `record.startMode` `instant`: `record/start` at once. `ready`: the area stays, not recording; the frame's handles pull its edges and corners, its edge moves it; the bar says its size, *Start* (`record/toggle` again, or the key) and *Cancel* (`record_area_cancel`, Escape).
- **While it records the area is moved, its size kept** (the video's): the frame's edge or the bar's grip ✥ drags it, `record/move` changes where the next frame is read. A frame is read from the whole desktop (`GetDC(None)`), so the rectangle goes anywhere across screens; what lies between screens is black; it is kept inside the rectangle holding every screen.
- **The frame lets the pointer through inside the rectangle** (Windows: its window is a ring, `window_ring`, `SetWindowRgn`), so what is under it stays usable; elsewhere the frame lets the pointer through whole and the bar's grip moves it.
- **A drag is the window's** (`record_area_drag { handle }`): it follows the pointer of the system (`cursor_position`, the pixels of the desktop) every 15 ms until the button is let go (`record_area_drag_end` from the page, or the button seen up, `GetAsyncKeyState`), across screens of any scaling; the page only says where it began.

The same command, the bar's *Stop* or the tray ends it: the windows closed, `record/stop`, the editor told and shown.

## The tray, the keys, the clipboard

- **The tray**: the commands of the whole app, the editor on a left click. Its words come from the editor (`tray_words_set`): the page knows the language. **One icon, whatever ended the app**: Windows keeps the icon of a process killed or crashed until the pointer passes over it, so the window the icon was made with is kept (`tray-icon.json` of the data folder) and the next start takes the icon left away before it makes its own (`tray_icon_left_remove` of `common-system`). **An icon Windows refused is asked for again** (`tray_see_to`): Explorer, when the machine is busy, refuses one, and the library asks once; the app would run with no icon at all. **`--quit` is sent before any data is read** (`quit_ask`), so the copy running is told at once.
- **The keys of the whole system** are registered at the start and after every `hotkey/set` (`hotkey_register`); what the system refuses is kept and answered by `hotkey_global_state` ([scap_impl_hotkey.md](scap_impl_hotkey.md#keys-of-the-whole-system)).
- **The clipboard** (rust-common's `common-clipboard`): an image put on it and taken from it; a text both ways (the shapes copied from an image are a text: [scap_impl_ui.md](scap_impl_ui.md#shapes-copied)).
- **An image copied keeps the name of its tab.** The clipboard has no place for a name: a program pasting an image names it itself (a browser: `image.png`, always). So the name goes in the picture, as the *Title* of its PNG (Windows). A program taking the PNG as it is reads it there: a page of a browser gets its very bytes, and the live editor of notes names the picture by it (`@Yamd/code-mirror/doc/file-take.md`). Everywhere else it is a picture as any other. Nothing else the file of a capture keeps (a drawing to be edited again) goes with it.

## The data folder

`SCAP_DATA_DIR`; else where `data-location.yaml` of the default folder says; else, developed (a debug build), `data-dev/` of the repository, kept out of git; delivered, **the folder `data` beside the folder of the executable** (`{exe dir}/../data`): a delivery replaces the folder of the executable and never the data ([scap_core.md](scap_core.md#the-data-folder)). The core opens its workspace there before any window is made; a data folder that cannot be opened ends the app, saying why. At its start the window first waits for the process it replaces (`--after pid`), then removes the data a person chose to delete when they moved it (`removePending`).

`data_change { path, start, old }` (the settings): the path read, the current data copied and checked (`start: current`), the location written, and the app started again (`app_restart`: a new process told `--after` this one, then this one quits, taking its icon out of the tray).

## What the pages may ask

`capabilities/default.json`: the commands above, the title of the window, the bar of a recording and the countdown dragged, the system's dialogs to choose a file or a folder, a file shown in the file manager or opened. The content security policy lets the pages read `scap:` as images, media and requests; style sources are left as written (`dangerousDisableAssetCspModification`: a nonce would turn off the styles Material UI writes).
