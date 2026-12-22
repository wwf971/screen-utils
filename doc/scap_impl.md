<!-- The implementation of Screen Capture: its layers and how they meet, the core and its apis, the screens read, images, recording, the command line, the tests. The model: scap_core.md -->

# Screen Capture: the implementation

```text
the pages (app/frontend)      the editor, the frozen screen a rectangle is chosen on, the bar of a recording:
  │                           React and the Material UI kit of react-comp-misc; plain script for the two small ones
  │  api_call { name, param } · api_call_bytes · scap: (files)        in a browser: http to scap serve
  ▼
the windows (app/src-tauri)   Tauri: no logic of what a capture is. The windows themselves, the tray, the keys
  │                           of the system, the clipboard, what follows a capture (shown, copied, saved)
  ▼
the core (core, crate scap)   every capability an api: { code, message, data }
  │                           capture · image_ops · record · name_format · hotkey · session · config · api
  ▼
react-doc-core                the files of react-doc's asset layer: frontend objects, items, versions, config layers
  ▼
{data}/workspace              a react-doc doc page holding the objects of the app
```

Each layer has its document: this one for the core, [scap_impl_window.md](scap_impl_window.md) for the windows, [scap_impl_ui.md](scap_impl_ui.md) for the pages, [scap_impl_hotkey.md](scap_impl_hotkey.md) for the commands and the keys, [scap_impl_build.md](scap_impl_build.md) for building and delivering.

## Answers

Every api answers `{ code, message, data }` and nothing else at the top level: code 0 a success, a negative code what kind of refusal (`core/src/error.rs`): -1 the request is wrong, -2 what it names does not exist, -3 the state does not allow it now, -4 never allowed, -5 a system outside the app failed (the screen, the disk, an encoder). What react-doc-core refuses is said in these codes (`core/src/store.rs`).

## The apis

An api is a name and one value, some with bytes beside it (`Api::call`, `Api::call_bytes`, `core/src/api.rs`). A transport adds no logic: the window's one command, `scap call`, `scap serve`.

```text
app/info      screen/list      zone/list          (app/info: delayList, the delays the menus offer: DELAY_LIST of config.rs)
config/get    config/set { key, value }           name/explain { format?, zone? }
config/export/plan             config/export { path? }         (a file of the settings: scap_core.md#the-settings-file)
config/import/read { path }    config/import { path, mode: replace | merge }
hotkey/get    hotkey/set { bindingList }
session/get
capture/take { mode: region | screen | window | repeat, rect?, screenId? }
capture/open { path }          capture/add { mode } + bytes (an image pasted)
frozen/take                    frozen/crop { token, rect, screenId? }     frozen/drop { token }
                               (rect: of the desktop, across screens; with screenId, of that screen in its own pixels)
capture/blank { width, height, color, grid?: none | dots | lines, gridSize? }   a whiteboard: a new tab of one color
image/encode { format: png, colorCount? } + bytes          a PNG of fewer colors (0: all), base64 (the compress mode)
capture/compress/apply { id, mode: replace | new, format: jpg | webp | png, path?, suffix? } + bytes  (written as they are)
capture/send/plan { idList, folder, mode: move | copy }    what sending would do, each: action, clash (a file of its name there)
capture/send { id, folder, mode, onClash?: replace | both | skip } (+ bytes: the picture as it is seen, when written)
folder/list { path }   folder/make { parent, name }   folder/places   folder/search { text, limit? }   fileSearch/state   fileSearch/start
capture/crop { id, rect, annotationList? }        capture/resize { id, width, height, annotationList? }
capture/image/set { id, annotationList? } + bytes   (what is drawn made part of the image)
capture/state/set { id, imageVersion?, annotationList? }     (undo, redo, a shape drawn)
capture/file/delete { id }      tab/release { id | idList }   trash/restore { id }   trash/delete { id | idList }   trash/clear
config/export/plan   config/export { path? }   config/import/read { path }   config/import { path, mode }
data/inspect { path }           record/move { x, y }
capture/open { path }  (a tab holding it shown, a closed one reopened; no picture or broken: refused; a drawing kept in it restored: scap_core.md#a-file-opened)
capture/forget { id }           capture/video/info { id }   capture/videoEdit/set { id, edit }   capture/video/apply { id, mode, path? }
capture/save/plan { id, format? }                 capture/save { id, path?, format? } (+ bytes)
capture/name/set { id, name }  (its file renamed with it; a name another file has refused: scap_core.md#renaming)
capture/file/delete { id }   (its saved file; the capture stays)
tab/activate { id }   tab/move { id, index }   tab/close { id | idList }   tab/closeOthers { id }
tab/closeAll          tab/restore { id? }      closed/clear
record/start { rect, format?, fps? }   record/pause { isPaused? }   record/state   record/stop
```

- **What changes the tabs answers `{ id?, session }`**: the session as it is after it. A page never works out the tabs itself.
- **A file of the core is read by its place** (`Api::file_get`): `capture/{id}/{version}` (the PNG of a version, as it lies on disk), `frozen/{token}/{screenId}.bmp`, `record/{id}` (the video), `send/{token}/{index}` (a picture of the same name in a folder sent to, which the last plan of sending found: nothing else of the disk is read by a page). The window serves them at `scap:`, the dev server at `/file/`.
- <a id="sent-to-a-folder"></a>**Sending to a folder** ([scap_core.md](scap_core.md#sent-to-a-folder)): `capture/send/plan` says, for each capture, what would be done (`move`, `copy`, `save`), its file's name there, and a file of that name there (`clash`: its size, its time, its pixels' size, its picture's place to compare), with the name keeping both would take (`bothPath`, common-system's `file_name_free`); `capture/send` does it for one capture, the page going through them. The file is moved or copied with the core free (common-system's `file_move`, `file_copy`: onto another drive, copied then taken away; never over another file), the capture read again after it. A picture written (never saved, changed since) comes from the page as it is seen, as Save's. The folders: `folder.rs` (a folder's folders read from the disk, those hidden left out; the places to start from, nothing read to make them). File Search: `file_search.rs`, a client of rust-common's `common-local-service` (its discovery file `FileSearch/api.json`, or `FSCH_API_FILE`; `search/simple` of kind folder); the tests serve a stand-in File Search with the same crate.
- **A picture with shapes over it is handed in by the page** (`capture/save` with bytes, `capture/image/set`): the page that shows the shapes draws them. `capture/save` without bytes writes the image as it is kept, and refuses when shapes are drawn over it.
- **A value of the config is checked as it will be read** (`config_check`): its declared type, range and values, then what the app reads of it (a format that parses, a zone that is one, a video format this machine writes). A value typed in the settings and a value of a file of the settings go through the same check; `hotkey/set` and an import check a binding alike (`binding_check`).
- The state held in memory is little: the frozen screens while a rectangle is chosen, the recording going, the session as it was read at the start (written at every change of it), the config through a read kept for two seconds.
- <a id="what-a-change-costs"></a>**What a change costs must not grow with the captures kept** (the tabs, the closed tabs, the trashbin: some five hundred captures, a thousand items, after ten days of use). It did: on Windows a capture took 1.7 s to become a tab, a tab shown 350 ms and its image 180 ms more, each spent finding items among all of them. Three things keep it small now. react-doc's core asks a folder once whether it is an item, parses an item list only when its text changed, and finds an item without reading every other one (`@react-doc-apps/react-doc-core-rust/doc/core_status.md#traps`). **The store remembers the items it read or wrote** (`store.rs`, `known`: their ids, their names, where their files lie; whole after the session is read, so a key it does not hold is the key of no item): a write asks the object for nothing it knows, and the file of a version named by its id is found without the object at all; what it remembers is tried, and asked again when it no longer holds (an item made or removed outside the app). **Its data are written with their events merged** (`ItemWrite::is_event_merged` of the core): the session is written at every change of the tabs, and each write left an event in its `item.yaml`, read and written whole at every write (1 200 events, 100 KB). And the file a capture was saved to is looked for once an answer, not twice. Now: a capture made about 100 ms, a tab shown, closed or drawn on about 25 ms, an image read 1 ms; what is left is a handful of files written whole and safely (two an item written, three an item made, the item list at every item made or removed).

<a id="the-screens"></a>

## The screens read

`core/src/capture/`. Everything is in **physical pixels of the virtual desktop**: the screens side by side as the system arranges them, the primary one at (0, 0), whatever the scaling of each screen.

- **Windows** (`win.rs`, GDI): the screens the system lists (`EnumDisplayMonitors`; their number: the primary first, then left to right, top to bottom), a rectangle copied (`BitBlt` of the screen with `CAPTUREBLT`: what is drawn over it included), the pointer drawn over the copy when asked (`GetCursorInfo`, `DrawIconEx`), the frame of the window in front as it is seen (`DWMWA_EXTENDED_FRAME_BOUNDS`: without its shadow). The process says it reads physical pixels (per-monitor DPI awareness) before anything is asked.
- **Elsewhere** (`stand_in.rs`): one screen of 1600 x 900 drawn from its coordinates, with a mark that moves with the clock. For developing the pages and testing the core on any machine; `SCAP_CAPTURE_STAND_IN=1` asks for it on Windows too. `app/info` says which (`isCaptureReal`).
- **Choosing a rectangle goes over frozen screens** (`frozen/take`): every screen is read at once and held in memory under a token; the windows show them, the rectangle chosen is cut from what was held (`frozen/crop`), so what was on the screen when the key was pressed is what is captured, menus and tooltips included. The time of the capture is the time of the freeze. **The rectangle is of the desktop and may reach across screens**: each screen's part is cut from what it held (`image_ops::compose`), what lies between screens of different sizes is black (as in a recording); the capture names the screen holding the most of it.
- `window_plain`: a window of the app hidden and shown at once (the fading the system gives a window turned off). Without it a window hidden for a capture is caught half faded.

<a id="images"></a>

## Images

`core/src/image_ops.rs`: PNG (what a capture is kept as: nothing lost; written fast while a person waits, small when a file is saved), JPEG (by `save.jpgQuality`), BMP (written with no work but copying: the frozen screen a rectangle is chosen on), read back, cut, scaled (Lanczos). Pixels are held as the system hands them (B, G, R, 255), which is also what the video encoder takes.

<a id="recording"></a>

## Recording

`core/src/record/`. A thread reads the rectangle at a steady pace (`record.fps`) and hands every frame, with the time it was read at, to an encoder writing the file as it goes: nothing is kept in memory but the frame in hand.

| format | written by | |
| --- | --- | --- |
| `mp4` | Media Foundation, the encoder Windows carries (`mp4_win.rs`): H.264, the hardware encoder of the machine when it has one | Windows alone; an even width and height (the rectangle loses a pixel when odd) |
| `gif` | the crate's own writer (`gif.rs`) | any machine; larger files, 256 colors a frame |

- **What cannot be recorded is refused at the start**: the file is opened and the first frame read before `record/start` answers.
- **A pause stops the clock of the video with the reading**: what was not recorded takes no time in it.
- The video is written straight into the save folder under the name of its capture (its time: the start). Stopped, it is a capture of kind `record`, a tab. No sound is recorded ([TODO](scap_impl_TODO.md)).

## The command line

`core/src/bin/scap.rs`: a client of the core like the window, for tests and for whoever develops the app; not delivered.

```text
scap screens                                         the screens of this machine
scap grab [--rect x,y,w,h | --screen ID | --window] [--pointer] --out FILE.png|.jpg|.bmp
scap record --out FILE.mp4|.gif [--rect x,y,w,h] [--seconds N] [--fps N] [--pointer]
scap video info FILE                                 a video's length, frames, key frames (borders), sound
scap video cut FILE --out FILE --from MS --to MS [--precise] [--no-sound]   a range cut (lossless unless --precise)
scap name [--format F] [--zone Z] [--time T]         the name a capture taken now is saved under
scap call <api> [json] [--data DIR]                  one api called, its answer printed
scap serve [--port N] [--data DIR]                   the apis over http, for the pages in a browser (feature dev-server)
```

`scap serve` (45430): `POST /api { name, param }`, `POST /api-bytes?name=&param=` (the bytes as the body), `GET /file/{place}`.

## Tests

```sh
cargo test -p scap                    # what is pure (formats, keys, images), a gif recorded from the stand-in screen,
                                      # the apis whole (core/tests/api_test.rs): tabs closed and reopened, a session read
                                      # again, an image cut, undone and saved under its name, keys set, a recording a tab,
                                      # the settings exported and imported back (merge, restore, a file of a later version);
                                      # the keys held to the cases of the page (core/tests/hotkey_case_test.rs)
cd app && npm run test:frontend       # the pages (doc/scap_impl_ui.md#tests)
```

The apis are tested over a data folder of their own each, against the stand-in screen: on a machine whose real screens are read (`capture::is_real`), the tests of the apis pass without running. The real screens, the video encoder and the windows are looked at on the Windows machine ([scap_impl_build.md](scap_impl_build.md#looking-at-the-windows-build)).

<a id="a-video-edited"></a>

## A video edited

`core/src/record/trim.rs`: what a video holds (`video_info`: its length, its frames, its *borders*, whether it has sound, whether it can be cut without encoding: `{ format, durationMs, hasSound, frameCount, fps, borderList, losslessWhyNot? }`) and a range of it written as another file (`video_trim`, `CutOption`). Two ways to cut, chosen by the edit (`isLossless`, the default):

- **Lossless: nothing encoded again**, as LosslessCut cuts. A video is key frames, each a whole picture, and frames told as changes of those before them (and after them: B-frames); a cut can begin only at a key frame, so the range is widened to the key frame at or before its start and the one at or after its end (or the end of the video): those are its *borders* (`borderList`, ms from the first frame shown), and the editor snaps its handles to them. An mp4 of H.264 is read by the crate `mp4` (`Mp4Source`: the tables of its samples, never their bytes until written), the samples of the range copied with their times, the video's parameters (SPS, PPS) and its AAC sound kept (unless `isSoundRemoved`), the tracks interleaved by time; a first frame shown after the video begins (B-frames) gets an edit list (`edit_list_add`), so the cut begins at 0. Anything else (HEVC, another sound, more than one set of parameters) says why (`losslessWhyNot`) and is cut the other way. A gif is whole frames: every frame is a border, kept as it is.
- **Precise: to the frame, encoded again.** A gif keeps the frames of the range as they are, the first and the last shortened to the range. An mp4 is read by a source reader of Media Foundation from the key frame before the range on, its frames converted to 32 bits a pixel, and those of the range handed to the encoder a recording uses (`mp4_win::mp4_trim`, Windows alone); the frames alone are written, the sound goes.

**A recording has a key frame each `record.keyFrameSeconds`** (1 s by default; the encoder of Windows chooses 3 s left to itself): the encoder is given its distance (`CODECAPI_AVEncMPVGOPSize` with the input type, `MF_MT_MAX_KEYFRAME_SPACING` on the output type), so a recording can be cut losslessly to the second. The precise cut writes its key frames at the same distance. ffmpeg is not carried: the cuts need only the boxes of an mp4 and the encoder Windows has.

`capture/video/apply` writes the range kept (`videoEdit`) over the file (written beside it first, the old file into the Recycle Bin, the new one put in its place) or as a new file the recording is bound to from then on; the cut runs with the core free for other calls; it answers where the cut was made (`video: { startMs, endMs, isLossless, timeMs, frameCount, size }`). Tested by `record::trim::tests` (the gif anywhere; the lossless mp4 anywhere, of `core/tests/fixture/key-frame-every-half-second.mp4`, H.264 with B-frames and sound, decoded by ffmpeg where it is; the precise mp4 on Windows, run with `SCAP_CAPTURE_STAND_IN=1`, over ssh as well) and `a_recording_is_edited_kept_cut_and_forgotten` (`core/tests/api_test.rs`). From the command line: `scap video info FILE`, `scap video cut FILE --out FILE --from MS --to MS [--precise] [--no-sound]`.
