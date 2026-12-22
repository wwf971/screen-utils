# Screen Capture

A screenshot and screen-recording tool for Windows. A system-wide key (`Alt+Q`) freezes the screens so you can drag a rectangle; what you took opens as a tab in an editor laid out like a classic desktop program (menu bar, toolbar, tabs, status bar). There you crop, resize, annotate, copy and save it. Written in Rust with Tauri windows; the whole app is one executable, `ScreenCapture.exe`.

## Why

It started as a way around some pain points of FastStone Image Capture, which it otherwise resembles. The first was closing a tab: there, a closed capture is gone. Here a closed tab can be reopened (`Ctrl+Shift+T`, again and again down the list), and the tabs, open and closed, are still there after a restart. The rest follows the same idea: nothing you captured should be lost by a slip, and everything should be reachable from the keyboard.

Trimming recordings borrows its design from [LosslessCut](https://github.com/mifi/lossless-cut): cut at key frames without encoding the video again, quick and with no loss, on a timeline that zooms into a long video and shows where such a cut can be made.

## What it does

- **Captures** a rectangle, the whole screen, the window in front, or the last rectangle again, at once or after a delay (3, 5, 10 seconds or your own) that leaves time to open a menu; **records** a rectangle as mp4 or gif. The recorded area can be moved while recording, and can be adjusted before the recording starts.
- **Annotates**: rectangles, ellipses, lines, arrows, pen strokes, highlighter, and text that stays readable on any background (a white outline and a shadow, or plain). Shapes keep handles to be resized after they are drawn; a text box either breaks its lines at its width or scales its letters, and a double click types a text again. An eraser cuts strokes where it passes or removes whole shapes. Shapes can be selected several at a time, and copied, cut and pasted between images.
- **Keeps the drawing editable in the PNG it saves**, if you choose: opened again, even on another machine, its shapes can still be moved, changed or removed (as Excalidraw and draw.io keep theirs in a PNG). Off by default, since the file then also holds what the shapes cover.
- **Trims recordings** on a timeline: drag the two ends of the range and the video shows that frame; a pointer plays it from the start of the range; zoom into the timeline of a long recording. By default the cut is **lossless**, as LosslessCut does it: the frames are copied, not encoded again, so it is quick and the picture stays the same, and the range snaps to the key frames, the only places such a cut can begin (the key frames are marked either way). Turned off, the cut is to the frame and encoded again. Saved over the file or as a new one.
- **Keeps your work**: closed tabs are reopened; a capture you release without a saved file waits in the trashbin for 30 days (configurable), a button of the toolbar; deleting a saved file keeps the capture in the app (the file goes to the Recycle Bin, and Save writes it again).
- **Names files from the time of the capture**, by a pattern you write (`${date:YYYYMMDD_HHmmssSS}${zone}` gives `20261212_02252200+09.png`; `${n}`, `${width}`, `${mode}` too), in the time zone you choose; png or jpg, saved to your Downloads folder unless you choose another.
- **Opens files dropped on its window** as tabs; a file already open shows its tab.
- **Lets you choose every key**, inside the editor or system-wide; a key another program already holds is reported, not silently lost.
- **Settings travel**: export them to a file and import them on another machine or after a reinstall; files from older versions stay readable.
- **English, 简体中文, 日本語**, switched from the menu bar. The data folder can be moved (with `~` and environment variables), its data copied there or left behind.

The real screens are read on Windows. On macOS and Linux a stand-in screen is drawn, so the editor and the core can be developed there.

**Download**: [`ScreenCapture-windows-x64.zip`](https://github.com/wwf971/screen-utils/releases/download/latest/ScreenCapture-windows-x64.zip) from the release [`latest`](https://github.com/wwf971/screen-utils/releases/tag/latest) (no version numbers yet: it is replaced by each release). Unzip it anywhere and run `app\ScreenCapture.exe`; it keeps its data in `data` beside `app`. Needs Windows 10 or 11 (x64) with the WebView2 runtime (part of Windows 11).

## How it is built

```text
core/                 the crate scap: every capability as an api; a command line (src/bin/scap.rs)
app/src-tauri/        the windows (Tauri): editor, the overlay over every screen, recording bar, tray, system-wide keys
app/frontend/         the pages (React, Material UI)
react-doc-package/    the package declaring the type of what is kept
doc/                  the model, the implementation of each layer, what is not built yet
```

What the app keeps (captures with every version of their images, settings, keys) is stored as frontend objects of a react-doc doc page, so a react-doc page can show the same data.

Building needs Rust, Node.js, and checkouts of four sibling projects: `rust-common` (Rust code shared with other programs: the data folder, the file name pattern, the Recycle Bin, a text kept in a PNG), `react-comp-misc` (the UI kit), `react-doc` (the key grammar) and `react-doc-core-rust` (the storage); where they are looked for is in [`doc/scap_impl_build.md`](doc/scap_impl_build.md).

```sh
cd app && npm install
node script-build/run-build.js win     # build/win/ScreenCapture.exe, cross-built on macOS (cargo-xwin, LLVM)
node script-build/run-build.js mac     # build/mac/ScreenCapture.app, with the stand-in screen
cargo test -p scap && npm run test:frontend
```

## Documents

- [`doc/scap_core.md`](doc/scap_core.md): what a capture, a tab, a recording, the settings and the keys are.
- [`doc/scap_impl.md`](doc/scap_impl.md) and the documents beside it: how each layer works.
- [`doc/scap_impl_TODO.md`](doc/scap_impl_TODO.md): what is not built yet.
- [`AGENTS.md`](AGENTS.md): where a coding agent starts.
