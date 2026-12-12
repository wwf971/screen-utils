<!-- The windows of Screen Capture (Tauri): the editor, the frozen screens, the windows of a recording, the tray, the keys of the system, the clipboard, the files of the core, the data folder. Parent document: scap_impl.md -->

# The windows

`app/src-tauri/src/main.rs`. The windows add no logic of what a capture is: the pages call the apis of the core by their names through one command, and read its files by one address. What is the window's own is what only a window can do.

| what | |
| --- | --- |
| `api_call { name, param }`, `api_call_bytes` (the bytes are the body, the name and the value come in headers) | an api of the core, run apart from the windows. Four names are answered by the window before the core is asked: `shell/clipboard/copy` (bytes: a PNG put on the clipboard), `shell/clipboard/paste` (an image of the clipboard made a tab), `shell/clipboard/copyText` (bytes: a text, UTF-8, put on the clipboard: the shapes copied), `shell/clipboard/text` (`{ text }`: what the clipboard holds as a text, empty when none). After `hotkey/set` and `config/import` the keys of the system are registered again |
| `scap:` (`http://scap.localhost/` on Windows) | the files of the core (`file/{place}`), a part of a file when a part is asked (a video played from its middle), readable by a canvas of the pages (`Access-Control-Allow-Origin`) |
| `command_run { api, params }` | a command of the whole app ([scap_impl_hotkey.md](scap_impl_hotkey.md#commands)): from a page, the tray, a key of the system |
| `scap:session`, `scap:record`, `scap:notice`, `scap:command` | what the window tells the editor: the session after a capture, the state of a recording, something to say, a command to run |

## The editor's window

`main`: the system's own title bar. **Closed, the app stays in the tray** (`window.isCloseToTray`) and its keys go on answering; *Quit* (the menu *File*, the tray) ends it. A second start of the app shows the editor of the first (single instance); a copy given a data folder of its own (`SCAP_DATA_DIR`: a test instance, a second workspace) runs beside it, its keys of the whole system refused while the first holds them. Started with `--hidden`, the app is its tray and its keys alone. **Started with `--quit`, it asks the copy running to quit** (the second start hands its arguments to the first, which runs `app/quit`: a recording going is stopped and kept, the icon of the tray removed), and starts nothing when none runs: the delivery replaces the exe so ([scap_impl_build.md](scap_impl_build.md#delivering)). **The app ends by quitting, never by being killed**: Tauri takes its icon out of the tray as it quits (`cleanup_before_exit`), and a process killed cannot, its icon left there until the pointer passes over it.

## A capture

```text
a key, the tray, a button ──► command_do("capture/region")
  the editor in sight, and a person wants it hidden?   ──► hidden (at once: window_plain), a moment waited
  frozen/take                                          ──► every screen read and held
  one window a screen (overlay-{screen}), placed over the whole of it, told what to show
  its page has drawn the screen (overlay_ready)        ──► shown; the one under the pointer takes the keys
  a rectangle let go (overlay_done)                    ──► the windows hidden; frozen/crop: a capture, a tab
  what follows (capture_after)                         ──► the editor told; copied, saved at once, the editor shown,
                                                           each when a person set so
```

- **The windows of the screens are made when the app starts** (`overlay_warm`), hidden, their page loaded: a key answers at once. A screen that appears later gets its window at the first capture; a window whose page is not ready yet is told once it is (`overlay_loaded`).
- **A window is placed in the pixels of its screen** (`overlay_place`), and placed once more when the system gave it another size on a screen of another scaling.
- The screen, the window in front and the last rectangle again are read at once, with no rectangle to choose (`capture_direct`).
- No capture starts while one is being chosen, nor while a recording goes.

## A recording

`record/toggle`: a rectangle is chosen as for a capture (the frozen screens let go), `record/start`, then two windows: `record-frame`, a line around the rectangle as it is recorded, which lets the pointer through; `record-bar`, under the rectangle (inside its bottom when the screen ends there). Both are kept out of what is read of the screen (`content_protected`), so neither is in the video. The same command, the bar's *Stop* or the tray ends it: the windows closed, `record/stop`, the editor told and shown.

## The tray, the keys, the clipboard

- **The tray**: the commands of the whole app, the editor on a left click. Its words come from the editor (`tray_words_set`): the page knows the language.
- **The keys of the whole system** are registered at the start and after every `hotkey/set` (`hotkey_register`); what the system refuses is kept and answered by `hotkey_global_state` ([scap_impl_hotkey.md](scap_impl_hotkey.md#keys-of-the-whole-system)).
- **The clipboard** (arboard): an image as pixels, both ways; a text both ways (the shapes copied from an image are a text: [scap_impl_ui.md](scap_impl_ui.md#shapes-copied)).

## The data folder

`SCAP_DATA_DIR`; else, developed (a debug build), `data-dev/` of the repository, kept out of git; delivered, **the folder `data` beside the folder of the executable** (`{exe dir}/../data`): a delivery replaces the folder of the executable and never the data. The core opens its workspace there before any window is made; a data folder that cannot be opened ends the app, saying why.

## What the pages may ask

`capabilities/default.json`: the commands above, the title of the window, the bar of a recording dragged, the system's dialogs to choose a file or a folder, a file shown in the file manager or opened. The content security policy lets the pages read `scap:` as images, media and requests; style sources are left as written (`dangerousDisableAssetCspModification`: a nonce would turn off the styles Material UI writes).
