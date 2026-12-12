# Screen Capture

Screenshots and recordings of the screen. A key of the whole system (`Alt+Q`) freezes the screens and lets a rectangle be chosen; what was chosen opens as a tab of an editor in the manner of a classic desktop program (a menu bar, a toolbar of large buttons, tabs, a status bar), where it is cut, scaled, drawn over, copied and saved. Rust, with windows of Tauri: one executable, `ScreenCapture`.

- **Capture**: a rectangle, the screen, the window in front, the last rectangle again; a rectangle recorded as a video (mp4, gif).
- **Every command has a key a person chooses**, in the editor or anywhere on the system; a key another program holds is said.
- **A file name made from the time of the capture**, by a format a person writes (`YYYYmmdd_HHMMSSffZZ` gives `20261212_02252200+09.png`), in the zone they choose; png or jpg.
- **A closed tab is reopened** (`Ctrl+Shift+T`, or any key): the tabs, and those closed, are there again when the app is opened again.
- **What it keeps are frontend objects of a react-doc doc page**, written by react-doc's Rust core: the captures with the versions of their images, the settings as config layers, the keys as a keyboard map.

Its model: [`doc/scap_core.md`](doc/scap_core.md); its implementation: [`doc/scap_impl.md`](doc/scap_impl.md) and the documents beside it; an agent starts at [`AGENTS.md`](AGENTS.md).

```text
core/                 the crate scap: every capability an api; the command line (src/bin/scap.rs)
app/src-tauri/        the windows (Tauri)
app/frontend/         the pages (React, the Material UI kit of react-comp-misc)
react-doc-package/    the react-doc package declaring the type of what is kept
doc/                  the model, the implementation, what is not built yet
```

```sh
launch-dev scap              # its windows, developed
launch-dev scap-app          # the editor in a browser, over a stand-in screen
launch-dev sc                # build the Windows exe here (--target mac: the mac app)
launch-dev sc-win            # build it and send it to the test machine
cargo test -p scap && (cd app && npm run test:frontend)
```

Needs Rust, node, and checkouts of react-comp-misc, react-doc and react-doc-core-rust ([`doc/scap_impl_build.md`](doc/scap_impl_build.md)).
