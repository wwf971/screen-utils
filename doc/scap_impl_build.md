<!-- Building, running and delivering Screen Capture; looking at the real Windows build from the Mac. Parent document: scap_impl.md -->

# Building and delivering

## What the pages take

`app/script-build/locate.js` finds, before anything is built: **react-comp-misc** (`SCAP_REACT_COMP_MISC`, else the checkout beside the year folders), whose Material UI kit the pages are drawn with, and **react-doc** (`SCAP_REACT_DOC`, else its checkout), for the one module of its source the keys are read by. The core takes **react-doc-core** by a path of its `Cargo.toml` (`../../../../react-doc-apps/react-doc-core-rust/core`), and **the crates of rust-common** the same way (`../../../rust-common/{error,system,data-folder,time-pattern,png-text}`: `@rust-apps/rust-common/AGENTS.md`). The repository stands in `2026/rust-apps/screen-utils/main/` (it was `2026/react-doc-apps/screen-capture/main/` until 2026-12-13): those paths, and the year folders `locate.js` looks beside, are from there.

<a id="running-it-from-the-source"></a>

## Running it from the source

Needs Rust (rustup, stable; `~/.cargo/bin` may not be on the PATH of the shell) and node.

```sh
launch-dev scap          # its windows (tauri dev) over the pages of vite (45431); data in data-dev/
launch-dev scap-app      # the editor in a browser: vite (45431) and scap serve (45430) over a stand-in screen
```

or by hand, in `app/`: `npm install`, `npm run dev`; `cargo run -p scap --features dev-server --bin scap -- serve` and `npm run dev:frontend`.

The screens are read on Windows. On another machine a stand-in screen is drawn ([scap_impl.md](scap_impl.md#the-screens)): the editor, the tabs, the settings and the core are developed there, the capture itself is looked at on Windows.

## Building

```sh
launch-dev sc                          # (screen-capture) the Windows exe, built here alone: nothing sent
launch-dev sc --target mac             # the mac app (--target win,mac: both)
cd app
node script-build/run-build.js win     # build/win/ScreenCapture.exe: one file, cross-built on macOS
node script-build/run-build.js mac     # build/mac/ScreenCapture.app (the stand-in screen)
```

The Windows build needs the Rust target `x86_64-pc-windows-msvc`, `cargo-xwin` and LLVM (`brew install llvm lld`), as the Migration check execution tool's does (`@react-doc-apps/db-migration/rust-check-exec/README.md`). On the machine the exe needs the WebView2 runtime (part of Windows 11) and nothing else. The icon: `app/icon/`, given out by the icon factory (`@icon-factory/README.md`), where it is drawn and kept in versions.

<a id="delivering"></a>

## Delivering

```sh
launch-dev sc-win              # (screen-capture-win, scap-win) build win, then ../copy_to_dest.py
```

`copy_to_dest.py` stands beside the repository (it names the test machine) and copies the exe to `Project-Code/.cache/screen-capture/app/` on pc-x17 when it is newer. The app keeps its data in `.cache/screen-capture/data/` there (`{exe dir}/../data`), which no delivery touches. **While the app runs on the machine (in its window or in the tray) its file cannot be replaced**, so the script, when the exe is newer than the one there:

1. finds the delivered app running (over ssh: the processes `ScreenCapture.exe` run from `app/`; a test instance in another folder is not it);
2. **leaves it running when it is taking a capture**: the windows it shows are read in the desktop session (a PowerShell script run by a scheduled task: an app's windows are seen there alone); one titled *Screen Capture: counting down*, *Screen Capture: choose a rectangle* or *Screen Capture: recording* is a capture going, and nothing is replaced (send again once it is done). Windows that cannot be read leave it running too;
3. asks it to quit, as *Quit* of its tray does: `ScreenCapture.exe --quit` run in the desktop session by a scheduled task (an app started over ssh has no desktop), and waits for it to end (20 s);
4. **ends it by force** (`taskkill /f`) when it did not quit: a version before `--quit`, or one that did not answer;
5. copies the exe;
6. starts it again in its tray (`--hidden`).

**A quit first, a kill only when it does not quit**: a process killed leaves its icon in the tray until the next start takes it away ([scap_impl_window.md](scap_impl_window.md#the-tray-the-keys-the-clipboard)); one of a version before that stays until the pointer passes over it. Should it still run after the kill, its file is renamed (`ScreenCapture.old-{time}.exe`; Windows lets a running exe be renamed) and the new one put in place for its next start; the old files are removed by a later delivery, once nothing runs them. The scheduled tasks and their files (`scap-deliver-*`, beside `app/`) are removed after.

<a id="releasing"></a>

## Releasing

While the project is young there are **no version numbers: one release, `latest`, replaced by each release** (the versions in `Cargo.toml`, `tauri.conf.json` and `package.json` stay as they are until the project is stable enough for numbered releases).

```sh
launch-dev sc-release          # (screen-capture-release) build win, then app/script-build/release-latest.js
cd app && node script-build/release-latest.js [--no-build]
```

The script zips `app\ScreenCapture.exe` as `ScreenCapture-windows-x64.zip` (**Windows only**: on macOS the app draws a stand-in screen, so no mac build is released), takes away the release `latest` and its tag, puts the tag on the commit checked out (which must be pushed: it refuses otherwise) and makes the release again; its notes say the commit and the time it was built. The download stays at one address: `https://github.com/wwf971/screen-utils/releases/download/latest/ScreenCapture-windows-x64.zip`.

<a id="looking-at-the-windows-build"></a>

## Looking at the Windows build

What only shows on Windows (screens of several scalings, the fading of windows, the content security policy of the built pages, the video encoder) is looked at there, from the Mac, over SSH (pc-x17 has an OpenSSH server):

- **The core alone**: the command line cross-built (`cargo xwin build -p scap --bin scap --target x86_64-pc-windows-msvc`), copied and run. Over SSH there is no desktop: `SCAP_CAPTURE_STAND_IN=1 scap record --out x.mp4` tests the encoder; the real screens are read in the desktop session, by a scheduled task (`schtasks /create … /it`, `schtasks /run`) running a `.bat` that writes a log.
- **The windows**: the exe started in the desktop session by such a task, in a folder of its own with `SCAP_DATA_DIR` (its own data), `SCAP_GLOBAL_KEY_OFF=1` (no key of the system), `WEBVIEW2_USER_DATA_FOLDER` (its own, so a copy a person has open is not disturbed) and `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9334`; then `ssh -L 9334:127.0.0.1:9334` and Playwright's `chromium.connectOverCDP('http://127.0.0.1:9334')`: every window is a page (the editor, the overlay over every screen, the bar of a recording), screenshots and presses work, and `window.__TAURI_INTERNALS__.invoke('command_run', { api: 'capture/region' })` starts what a key would. A rectangle is dragged with the mouse of the overlay's page.
- **A test instance is ended by its own quit**, over the debugging port: `window.__TAURI_INTERNALS__.invoke('command_run', { api: 'app/quit' })`; only one that does not answer is ended by its process id, never by its name (a person may have their own copy open). **A process killed (`taskkill /f`) leaves its icon in the tray** until the pointer passes over it: the icons a person sees multiplied in the tray are those of processes killed.
- **A test instance takes no key of the system**: started with `SCAP_GLOBAL_KEY_OFF=1`. Without it, a test copy started while the person's own copy is not running takes their keys, and what they press (a capture, a recording of their screen) goes to the test copy (2026-12-13).
- **A test instance runs beside the person's own copy**: given `SCAP_DATA_DIR`, the app is not single-instance ([scap_impl_window.md](scap_impl_window.md#the-editors-window)). A tab to draw on without reading the person's screen: an image made in the page, handed to `capture/add { mode: paste }` by `api_call_bytes`. Never Save from it: the save folder is the person's Downloads.

Things found this way: a window hidden for a capture was caught half faded (`window_plain`); a button of the toolbar with a tooltip is named by its tooltip, key included (`Save (Ctrl+S)`); a key another program holds is refused by the system (said in the editor).
