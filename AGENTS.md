# Agent guide

Screen Capture (`scap`): screenshots and recordings of the screen, taken by keys of the whole system, edited in tabs. This repository is the app; the folder holding it (`../AGENTS.md`) and the one above (`../../AGENTS.md`: react-doc-apps, what its projects share) are read first.

```text
core/                    the crate scap: every capability, an api each; no window (doc/scap_impl.md)
  src/capture/           the screens read (Windows: GDI; elsewhere a stand-in)
  src/record/            a rectangle recorded (mp4 by Media Foundation on Windows; gif anywhere)
  src/name_format.rs     the format of file names, in a zone
  src/hotkey.rs          keyboard maps in react-doc's grammar; hotkey/default.yaml: the default keys
  src/session.rs         the tabs: captures open, closed, reopened
  src/store.rs           the one place knowing react-doc-core: frontend objects of the workspace
  src/api.rs             the apis by name: { code, message, data }
  src/bin/scap.rs        the command line (tests, development; scap serve for the editor in a browser)
app/src-tauri/           the windows (Tauri): the editor, the frozen screens, the bar of a recording, the tray,
                         the keys of the system, the clipboard (doc/scap_impl_window.md)
app/frontend/            the pages: index.html (the editor), overlay.html, record.html (doc/scap_impl_ui.md)
app/script-build/        run-build.js (mac, win), locate.js (react-comp-misc, react-doc)
react-doc-package/       the react-doc package screen-capture: the type of the object holding the captures
doc/                     scap_core.md (the model), scap_impl*.md (a layer each), scap_impl_TODO.md
```

## When about to do something, read this first

- **Anything**: `doc/scap_core.md`: what a capture, a tab, a recording, the config and the keys are, and where each is kept.
- **A capability** (a capture mode, an operation on an image, a setting): `doc/scap_impl.md`. **It is an api of the core** (`core/src/api.rs`), tested by `core/tests/api_test.rs` against the stand-in screen; the window and the pages only call it. A setting is a declared key of `core/src/config.rs`, drawn by the settings from its declaration.
- **A piece of UI**: `../../AGENTS.md` (*The general components*), then `doc/scap_impl_ui.md`. **The menu bar, the toolbar, the tabs, the status bar and the field of a key are components of react-comp-misc's Material UI kit** (`MenuBar`, `ToolRibbon`, `TabStrip`, `StatusBar`, `HotkeyField`); what they lack is added there, general. Every text goes through `t()` and has its Japanese and Chinese (`app/frontend/src/i18n-ja.js`, `i18n-zh.js`; `npm run test:frontend` holds them).
- **A command or a key**: `doc/scap_impl_hotkey.md`. **A command is a line of `core/src/command.rs`; its default key a line of `core/hotkey/default.yaml`; the grammar is react-doc's** (`core/tests/fixture/hotkey-case.json` holds the core and react-doc's module to the same cases).
- **What is kept on disk**: `core/src/store.rs` and `react-doc-package/screen-capture/type.yaml`. **Items are written by react-doc-core** (`../../react-doc-core-rust/`, `doc/core_embed.md` there); never a file of the asset layer written here by hand.
- **The windows, the tray, the keys of the system**: `doc/scap_impl_window.md`. **Look at the real Windows build** (`doc/scap_impl_build.md#looking-at-the-windows-build`): screens of several scalings, the fading of windows and the content security policy only show there.
- **Build or deliver**: `doc/scap_impl_build.md`. `launch-dev sc` (build here), `launch-dev sc-win` (build and send to the test machine).
- **What is not built yet**: `doc/scap_impl_TODO.md`.

## Tests

```sh
cargo test -p scap                    # the core: formats, keys, images, the apis whole against the stand-in screen
cd app && npm run test:frontend       # the pages: shapes, the keys against the core's cases, every word translated
```

A change is committed only when asked. A commit message is one line, highly summarized, the principal before its properties.
