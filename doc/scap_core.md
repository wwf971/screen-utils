<!-- The model of Screen Capture: what a capture, a tab, a recording, the config and the keys are, how they relate, where each is kept. The implementation of each layer: scap_impl*.md -->

# Screen Capture: the model

Screen Capture takes pictures and videos of the screen. A key of the whole system freezes the screens and lets a rectangle be chosen; what was chosen is a **capture**, shown as a **tab** of the editor, where it is cut, scaled, drawn over, copied and saved under a name made from the time it was taken. A rectangle can also be **recorded** as a video. Nothing a person captured is lost by closing its tab: a closed tab is reopened.

```text
a key of the system ──► the screens frozen ──► a rectangle chosen ──► a capture ──► a tab of the editor
 (alt+q, anywhere)       (one window a screen)                          │             cut, scaled, drawn over
                                                                        │             copied, saved as png / jpg
                                                                        ▼
                                              kept as items of a frontend object of the workspace
                                              (a react-doc doc page), its image a version per change
```

## What there is

| | what | kept as |
| --- | --- | --- |
| **capture** | a picture taken: its name, when and how it was taken, its size, its image, what is drawn over it, where it was saved | an item `capture.{id}` (yaml) and an item `capture.{id}.image` (PNG), which the first manages |
| **recording** | a video of a rectangle: a capture of kind `record`, whose file was written as it was recorded | an item `capture.{id}`; the video itself is a file of the save folder, never an item |
| **session** | the tabs: which captures are open, in which order, which one is shown; which are closed, the newest first | one item `session` |
| **config** | what the app does as a person set it | config layers of an object of type `app-config.config` |
| **keyboard maps** | which key runs which command | the default map of the app, and the keyboard map of the workspace |

## A capture

```yaml
id: w7mpxfuq4ij
kind: image                  # image | record
name: 20261212_02252200+09   # the name it is saved under, without extension: made when it was taken
number: 7                    # the seventh capture taken
time: 2026-12-12T02:25:22.004+09:00   # when it was taken, with its zone
mode: region                 # region | screen | window | file | paste | record
width: 1050
height: 787
source: { rect: { x: 525, y: 438, width: 1050, height: 787 }, screenId: "1" }   # or { path } of a file opened
imageVersion: w7mpxfvxwj4    # the version of its image that is shown
annotationList: []           # what is drawn over the image, in the pixels of the image, in the order drawn
saved: { path: C:\…\20261212_02252200+09.png, time: …, stamp: … }   # absent: never saved, or its file deleted
deleted: { path: C:\…\20261212_02252200+09.png, time: …, stamp: … } # its file deleted by a person (absent: never)
videoEdit: { startMs, endMs, isLossless, isSoundRemoved }  # of a recording: what its edit keeps, until applied (absent: none, the default: lossless)
```

- **The name is made once, when the capture is taken**, from the format and the zone set then ([The file name format](#the-file-name-format)): the time in it is the time of the capture, never the time of the save. A format changed later names the captures taken later.
- **The image is never changed in place.** A cut, a new size, what is drawn made part of the image: each writes a new version of the item `capture.{id}.image`, and the capture names the version shown. Undo names an earlier version again (the asset layer's checkout): nothing is recomputed.
- **What is drawn over the image stays apart from it** (`annotationList`) until a person makes it part of the image: a shape is moved or removed as long as it is one. The picture that is saved or copied is the image with the shapes over it, drawn by the page that shows it, so what is seen is what is written.
- **Whether it holds something no file holds** (`isDirty`, the red ◆ on its tab and before its path in the status bar) is said, never kept: the picture was never saved, what it looks like now (`stamp`: the version of its image and what is drawn over it) is not what was saved, or its file is deleted or gone (`isFileFound`, read whenever the session is read).
- <a id="forget"></a>**Forget** (`capture/forget`) ends what binds a capture to its file, the file left as it is: a picture is bound to no file from then on (its image kept, it holds what no file holds: Save asks where); a recording, which the app keeps nothing of but its file, leaves the app with what was kept of it (its edit).
- **A file opened is that file**: its name is the file's, and Save writes it back where it is.
- <a id="deleting-the-file"></a>**The file of a capture is deleted, the capture stays** (*Delete the saved file*, `capture/file/delete`): while it is saved and its file is there, the file goes to the Recycle Bin (on Windows; removed on the stand-in platforms) and the capture stays a tab, its image and what is drawn over it kept, no longer saved, remembering where its file was (`deleted`). Its file gone, it holds what no file holds (◆); Save writes the file again where it was. **To forget a capture too**, its tab is closed and not reopened: what falls off the closed tabs is removed for good. A recording's file is deleted the same way; the app keeps no copy of a video, so its tab then only says where the file was.

## The session

```yaml
number: 12                       # how many captures were taken
tabList: [id, id, id]            # the tabs, in their order
activeId: id                     # the tab shown
closedList:                      # the newest first
  - { id, time, index }          # when it was closed, where its tab stood
trashList:                       # the captures released while no file held them, the newest first
  - { id, time }                 # when it was released
rectLast: { x, y, width, height }   # the rectangle captured last ("capture the last rectangle again")
```

**A tab closed is not removed.** Its id moves from `tabList` to the head of `closedList`; *Reopen the closed tab* (`tab/restore`, `ctrl+shift+t` by default, any key a person binds) puts the newest back where it stood and shows it, again and again down the list; a closed tab is also reopened by name from the menu *Tab*. What falls off the end of the list (`tab.closedKeepCount`, 30) is released. The session is kept, so the tabs, what can be reopened and the trashbin are there when the app is opened again.

<a id="release-and-the-trash"></a>**Close or release.** *Close the tab* keeps the capture among the closed tabs, to be reopened. *Release the tab* (`tab/release`, `ctrl+shift+w`; also a closed tab falling off the closed tabs) lets go of it:

| the capture released | becomes |
| --- | --- |
| a picture saved, its file there, unchanged since | removed for good, with its items: the file holds it |
| a picture never saved, changed since it was saved, or whose file was deleted or is gone | **into the trashbin** (`trashList`): kept `trash.keepDays` days (30), then removed for good |
| a recording | removed for good: the app keeps nothing of it but its file |

The trashbin (*Trashbin* of the toolbar, its count of what waits on its icon; *Tab › Trashbin…*) lists what it holds with its picture, when it was released and how long it still waits; a capture is restored as a tab, deleted for good, or the trashbin emptied at once. What waited longer than `trash.keepDays` is removed when the app starts and whenever a capture is released.

## Where it is kept

**What the app keeps are frontend objects of a react-doc doc page**, the workspace of its data folder (`@react-doc/main/doc_page_impl_desktop.md`): the app writes them itself, in the files of react-doc's asset layer, through react-doc's Rust core (`@react-doc-apps/react-doc-core-rust`); no react-doc process runs. A react-doc dev server pointed at the workspace shows the same objects.

```text
{data}/                                          SCAP_DATA_DIR; delivered: the folder data beside the folder of the exe
  workspace/                                     a doc page (packages app-config and screen-capture)
    .doc-page/object-frontend/{id}--Captures/    type screen-capture.session (react-doc-package/screen-capture/type.yaml)
      item/local/session/…                         the session
      item/local/capture/…                         a capture each
      item/local/image/…                           the image of each: item.yaml, a file a version
    .doc-page/object-frontend/{id}--Config/      type app-config.config: declare.screen-capture, local.main
    .doc-page/hotkey/main.yaml                   the keys a person changed
```

- The partition of the captures is `local`, kept out of git: what a person captures is of this machine.
- The type refuses items coming in from a doc page (`isIncomingRefused`): the app is where they change.
- A recording's video and a saved picture are files of the **save folder** (`save.dir`; empty: the Downloads folder of the account, where a person looks for what a program gave them), outside the workspace: they are what a person takes away.

<a id="the-file-name-format"></a>

## The file name pattern

The name a capture is saved under is a text with values in `${…}`, read **at the time the capture was taken**, in the zone a person chose (`core/src/name_format.rs`: the values of a capture; the time, its tokens and the zone are rust-common's `common-time-pattern`):

| value | gives |
| --- | --- |
| `${date:YYYYMMDD_HHmmss}` | the time, written by the tokens of moment.js and dayjs: `YYYY` `YY` year, `MM` `M` month, `DD` `D` day, `HH` `H` hour (00 to 23), `hh` `h` hour (01 to 12), `A` `a` AM/PM, `mm` `m` minute, `ss` `s` second, `SSS` milliseconds, `SS` hundredths, `S` tenths, `Z` the zone as `+09:00`, `ZZ` as `+0900`; `[text]` stands as it is (a word holding letters of a token: `[at]`) |
| `${date}` | `${date:YYYYMMDD_HHmmss}` |
| `${zone}` | the zone, short: `+09` (`+0530` where it has minutes) |
| `${n}`, `${n:4}` | the number of the capture (at least 4 digits) |
| `${width}`, `${height}` | its size in pixels |
| `${mode}` | region, screen, window, record, file, paste |
| `$$` | a `$` |

`${date:YYYYMMDD_HHmmssSS}${zone}` (the default) gives `20261212_02252200+09`, the form of react-doc's own time texts. **Everything outside `${…}` stands as it is written.** What a file name cannot hold (`\ / : * ? " < > |`) becomes `_`. A name taken in the save folder gets `_2`, `_3`.

The zone (`save.zone`): `local` (the zone of the machine, as it is at that time), `UTC`, a distance from UTC (`+09:00`), or a zone by its name (`Asia/Tokyo`: its distance as it is at that time, summer time included). The settings show what a pattern gives now, each value marked, and the values and tokens to put in by a click.

**The first versions wrote a format of bare tokens** (`YYYYmmdd_HHMMSSffZZ`, `{n}`, `[text]`): such a format kept by a person is written once in this syntax when the app opens (`format_upgrade`: the tokens side by side become one `${date:…}`, `ZZ` becomes `${zone}`; the same name either way), and so is one in a file of settings being imported.

## The config

The settings are **semantic config** of the app: keys declared by the app (`core/src/config.rs`: key, type, default, label, group), kept as config layers of react-doc's package app-config. With nothing set every key is its default and no object exists; the first change makes the object, the declaration `declare.screen-capture` and the layer `local.main`.

| group | keys |
| --- | --- |
| save | `save.dir`, `save.nameFormat` (the file name pattern), `save.zone`, `save.format` (png, jpg), `save.jpgQuality`, `save.isEditKept` (off: [a drawing kept in its file](#a-drawing-kept-in-its-file)), `save.isAskEachTime` |
| capture | `capture.isPointerIncluded`, `capture.isWindowHidden`, `capture.isWindowShown`, `capture.isCopied`, `capture.isSavedAtOnce` |
| record | `record.format` (mp4, gif), `record.fps`, `record.startMode` (`instant`: recorded as soon as the rectangle is chosen; `ready`: the rectangle stays to be moved and resized, recorded on *Start*), `record.keyFrameSeconds` (1: a key frame of an mp4 each second, where a lossless cut may be made), `record.isPointerIncluded` |
| edit | `edit.mode`: `everyday` (the default: a press on a shape selects it whatever tool is in hand) or `precise` (a tool draws wherever it is pressed, Select alone selects); `edit.textResize`: how a text follows its box resized, `wrap` (the default: its letters keep their size, the width breaks its lines) or `scale` (its letters grow and shrink with the box) |
| tab | `tab.closedKeepCount`, `trash.keepDays` |
| window | `window.isCloseToTray`, `app.language` (`auto`: the system's; `en`, `zh`, `ja`; also chosen by the language button of the menu bar) |

A value typed is checked as it will be read before it is written (a pattern that does not parse, a zone that is none are refused, and nothing is written).

<a id="a-drawing-kept-in-its-file"></a>

## A drawing kept in its file

A PNG saved can keep its drawing (`save.isEditKept`, *File › Keep the drawing editable in saved PNGs*; off by default): **opened again, here or on another machine, by an app that has forgotten the capture, its shapes are edited again**, moved, changed, removed. Done as Excalidraw keeps its scene in a PNG and draw.io its diagram, there being no standard for an editable picture: a text chunk of the PNG (`iTXt`, compressed) named `application/vnd.screen-capture.edit+json`, which every reader of PNG skips and `exiftool` lists (`core/src/edit_file.rs`; the chunk put in and read back by rust-common's `common-png-text`). It holds a JSON document:

```yaml
format: screen-capture.edit
formatVersion: 1
id, name, time, mode, width, height      # the capture it was saved from
annotationList: [...]                    # the shapes, as the capture keeps them
image: { type: image/png, data: … }      # the picture under them (base64): the shapes are drawn into the pixels of the file
pictureHash: sha256:…                    # of the pixels saved (RGB)
```

- **The file then holds the picture as it was before the shapes: what a shape covers can be read from it.** So it is chosen, and the setting says so; a picture whose covered parts must not be seen is saved without it. The file grows by about the size of the picture.
- Only shapes are kept: a picture saved with no shape is its own file. A JPEG keeps nothing (its pixels are not those saved, and its segments are small): a drawing to keep is saved as PNG.
- **Opened** (*File › Open*, a file dropped on the window), a PNG holding a drawing whose pixels are still those it was saved with (`pictureHash`) becomes a capture of the picture under the shapes, its shapes over it, bound to the file and not changed since (no ◆). **Changed since by another program** (its pixels), it opens as a plain picture and says so: the drawing would no longer match it.

<a id="a-file-opened"></a>

## A file opened

*File › Open* and a file dropped on the editor's window (any number at once) do the same (`capture/open`): **a file a tab already holds** (saved to it, or opened from it) **shows that tab**, and a closed tab holding it is reopened; **a file that is no picture the app opens (PNG, JPEG, BMP), or is broken, makes no tab** and is said; a PNG keeping a drawing opens as it ([above](#a-drawing-kept-in-its-file)); anything else is a new tab bound to the file.

<a id="the-data-folder"></a>

## The data folder

What the app keeps is the folder `workspace/` of its data folder; nothing else of that folder is the app's (`core/src/data_dir.rs` over rust-common's `common-data-folder`). The data folder is, in order:

1. `SCAP_DATA_DIR` (a test instance, a second workspace): fixed, not changed from the app;
2. where `data-location.yaml` of the default folder says (`path:`, written when a person moves the data);
3. the default folder: delivered, `data` beside the folder of the exe; developed, `data-dev/` of the repository.

**A path is kept as it was typed and read at every start**: `~` is the home folder, `%NAME%`, `$NAME` and `${NAME}` variables of the environment (`%USERPROFILE%\Screen Capture` moves with the account). A path that cannot be read (a variable not set on this machine) leaves the default folder in use, and the settings say why.

**Changing it** (*Settings › General › Where the app keeps its data › Change…*, one question a step): where (typed, chosen, or the default folder; what it holds is said), what the new folder starts with (**the current data**, copied there and checked file by file; **the data already there**; **nothing**), what becomes of the data left (**kept**, or **deleted**: removed at the next start, once nothing reads it, its `workspace/` alone). Then the app starts again on the new folder (the new process waits for the old one to end, `--after`).

<a id="the-settings-file"></a>

## The settings file

**What a person set is written into a file and taken back** (Settings › Export… / Import…, File › Export the settings… / Import settings…): a backup, a reinstall, another machine. One file holds the keys of the config a person set and the keys of the keyboard they changed (`core/src/settings_file.rs`, apis `config/export`, `config/import/read`, `config/import`):

```yaml
format: screen-capture.settings       # what the file is
formatVersion: 1                      # the shape of the file
app: { name: Screen Capture, version: 0.1.0 }
time: 2026-12-12T20:15:02.123+09:00   # when it was written, with its zone
setting:                              # the keys of the config a person set, nested as a config layer holds them
  save: { dir: 'D:\captures', format: jpg }
  edit: { mode: precise }
hotkey:                               # the person's own keyboard map: what differs from the default keys
  bindingList:
    - { key: alt+q, api: null }
    - { key: f9, api: capture/region, when: global }
```

**A file written by one version is read by every later one.** What makes it so:

- **Only what a person set is written, never a default.** A default a later version changes reaches whoever never set that key, a restore included.
- **Every value stands under the semantic key the app declares** (`save.dir`, the key of the config layers), **every key of the keyboard in react-doc's grammar** (`{ key, api, when }`): names that outlive a version. A value read is checked as a value typed in the settings is.
- **A key or a command renamed later is read under its new name**: a line of `KEY_RENAME_LIST` or `COMMAND_RENAME_LIST` added with the renaming, never taken out.
- **A shape of the file changed later gets a step of `upgrade`**, from one `formatVersion` to the next: an earlier file is lifted step by step to the shape the version reading it knows.
- **What a version does not take is left out and said, never a failure**: a setting it does not declare, a command that is none, a value its key refuses, a key that cannot be bound so. A file of a later version is read for what this version knows, and says so. A file that is not a file of the settings (no `format: screen-capture.settings`) is refused whole.

**Taking a file shows first what it would change** (`config/import/read`: an entry a setting or a key, with its value now and after, and whether it is taken, goes back to its default, or is left out and why), then takes it one of two ways:

| mode | what is taken |
| --- | --- |
| `replace`, **Restore** (the default) | the settings and keys of the file; what a person set that the file does not goes back to its default: the app is as it was when the file was written |
| `merge`, **Merge** | only what the file sets; the rest stays as it is (a binding of the file takes the place of the person's own binding of the same key) |

## The keys

A key runs a **command** (`capture/region`, `tab/restore`: `core/src/command.rs`); which key runs which is said by **keyboard maps** in react-doc's grammar and files, stacked: the default map of the app, then the keyboard map of the workspace, which holds only what a person changed. A binding `when: global` is a key of the whole system: it answers while another program has the focus. Every command can be given a key, two keys, or none, in the settings. Its design: [scap_impl_hotkey.md](scap_impl_hotkey.md).
