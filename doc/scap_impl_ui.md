<!-- The pages of Screen Capture: the editor (its lines, the canvas, what is drawn over an image, the settings), the frozen screen a rectangle is chosen on, the bar of a recording, the words. Parent document: scap_impl.md -->

# The pages

Three pages (`app/frontend/`: `index.html`, `overlay.html`, `record.html`), built by vite into the windows. The editor is React with react-comp-misc's Material UI kit; the two small pages are plain script, there the moment they are needed.

<a id="the-editor"></a>

## The editor

The window of a classic desktop program, every line of it a general component of the kit; `src/view/App.jsx` says what they hold.

```text
┌ MenuBar ──────────────────────────────────────────────────────────────┐
│ File  Capture  Edit  View  Tab   ↶ ↷                      文A English ⌄│   every entry a command, its key at its right; the language
├ ToolRibbon ───────────────────────────────────────────────────────────┤
│ Open  Save▾ │ Rectangle▾  Record │ Zoom in  Zoom out  100%▾ │ Draw    │   an icon over its word; what finds no room: »
│ Resize  Crop │ Copy  Paste │ Settings                                 │
├ the tools of drawing (while Draw is on) ──────────────────────────────┤
│ ↖ □ ○ ─ ↗ ✎ ▬ T ◇ │ colors │ line width │ text size [Outlined|Plain] │   the eraser in hand: what it removes, its size
├ TabStrip ─────────────────────────────────────────────────────────────┤
│ ◆ 20261212_02252200+09 ×  │  20261212_02260311+09 ×  │ …        ◀ ▶   │   ◆: it holds something no file holds
├ the place of the tab shown ───────────────────────────────────────────┤
│              the image on a grey ground (EditorCanvas)                │   a recording: its video (RecordView)
├ StatusBar ────────────────────────────────────────────────────────────┤
│ 7 / 11 │ Size: 2274 x 555 │ Zoom: 100% │ where it is saved │ taken at │
└───────────────────────────────────────────────────────────────────────┘
```

- **The language** is the kit's `LanguageButton` at the right end of the menu bar (English, 简体中文, 日本語, the one shown ticked): a choice is the setting `app.language`, written at once. The settings say it too, with *System* beside them.
- **A control is a command** (`src/command.js`, [scap_impl_hotkey.md](scap_impl_hotkey.md#commands)): an entry of a menu and a button of the toolbar name one, show the key bound to it now, and are greyed out with the reason while it cannot be run (`commandWhyNot`).
- **A tab** is named by its capture (the name it is saved under), marked while it holds something no file holds, closed by its cross or the middle button, dragged to another place, with a menu on a right click (close it, the others, all; reopen the closed tab; show its file). *Tab › Closed tabs* lists what can still be reopened, by name.
- <a id="the-menu-of-a-capture"></a>**A right click on a tab, its image or its video opens the menu of the capture** (`menuEntryList`): on the image, Copy and Paste first; then Save, Save as, Show in folder, Copy the path, *Delete the saved file*; then Close, *Release*, close the others, all; reopen a closed tab, the trash. An entry that cannot be used now is greyed and says why under the pointer. **The browser's own menu** (back, reload, save as, print) never opens: the page takes the right click everywhere but where something is typed.
- **The trashbin** (`TrashDialog`, *Trashbin* of the toolbar, *Tab › Trashbin…*, the line after a release): each capture with its picture, its name and size, when it was released, how long it still waits; *Restore*, *Delete for good*; *Empty the trashbin* asks first ([scap_core.md](scap_core.md#release-and-the-trash)).
- **The data folder** (`DataDirDialog`, the settings): a questionnaire of four steps, the folder typed or chosen and read as it will be (what it holds said), what it starts with, what becomes of the data left, what will be done; the last step is the window's, greyed in a browser with why ([scap_core.md](scap_core.md#the-data-folder)).
- **The status bar** says which tab of how many, the size of the image, the zoom, the rectangle selected, a recording going, where the capture was saved (a press shows the file in its folder), when it was taken, with its zone.
- **What happened is said in a line at the bottom left** (a file saved, with *Show in folder*; what an api refused), never in a dialog to press away.

<a id="the-store"></a>**The store** (`src/store.js`): the session as the core keeps it, the config, the keys, and what is of the page alone (the tool in hand, the zoom of each tab, the rectangle selected, what can be undone). **The core is the truth of the tabs**: every change of them is an api whose answer is the session after it; the window tells the page a capture taken by a key of the system (`scap:session`), and the page reads the session again whenever it comes back into sight.

<a id="the-canvas"></a>

## The canvas

`src/view/EditorCanvas.jsx`: the image of the tab shown at its zoom on the grey ground, the shapes over it as SVG in the pixels of the image, the rectangle selected with its handles. **A zoom of 1 is a pixel of the image on a pixel of the screen**, whatever the scaling of the screen; a tab opens at 1, or with its whole image in sight when the image is larger than the place. Ctrl + wheel zooms.

| tool | on the image |
| --- | --- |
| Select | a drag selects a rectangle (cut to it, copy it); a drag inside it moves it, its eight handles resize it; a press on a shape selects it ([Shapes selected](#shapes-selected)); Delete removes what is selected; Escape, Ctrl+D let go |
| Rectangle, Ellipse, Line, Arrow, Pen, Highlighter | a drag draws it, in the color and the width of the bar; Shift keeps a rectangle square and a line at a step of 45°. In everyday editing a press on a shape selects it instead. **Draw turned on puts the pen in hand**; turned off, Select |
| Pen | **a line drawn by hand is a smooth curve** (`isSmooth`, `pathOf`): every place the pointer was at is read (the coalesced events of a move), kept to a tenth of a pixel, never rounded to whole pixels, those less than a pixel of the screen from the last one left out (the jitter of a hand), and drawn as a curve through the middles of its stretches. What the eraser leaves of it is a curve too; what it leaves of a rectangle or an ellipse keeps straight stretches and its corners |
| Text | a press opens a field where the text will stand, drawn as it will be (its style, its fonts): Enter keeps it, Shift+Enter breaks the line, Escape drops it. **Outlined** (the default: a wide white edge and a soft shadow, read over any picture) or **Plain**. **A double click on a text types it again** where it stands, in its own size and style (emptied, it is removed) |
| Eraser | a drag erases what it passes over, a circle of its size under the pointer: a line cut where it passes, or a shape whole ([The eraser](#the-eraser)); Escape while it is dragged keeps nothing of the drag |

<a id="what-is-drawn-over-an-image"></a>**What is drawn over an image** (`src/draw/shape.js`, pure) is a list of shapes in the pixels of the image, kept with the capture until made part of it. **One function draws a shape for the page and for the picture that is saved** (`shapeSvg`): the picture (`picture` of the store) is the image with the SVG of its shapes drawn over it on a canvas, so what is seen is what is written; its text is set in fonts of the system, named there, as a picture made of SVG loads no font of a page. A change of the shapes is seen at once and written after, in the order it happened (`annotationSet`).

- **A shape is one element, drawn again only when it changed** (`ShapeNode`): a shape is replaced, never changed in place, so a move of the pointer that draws, moves or erases one shape leaves the others as they stand.
- **Undo and redo** go over the states of a capture (`{ imageVersion, annotationList }`): the image of a state is a version of its item, shown again by `capture/state/set`. What can be undone is kept while the editor is open.
- **Crop** cuts the image to the rectangle selected, the shapes moved with it; **Resize** (`ResizeDialog`: width, height, percent, the proportion kept) scales the image and the shapes.
- **Copy** puts the shapes selected on the clipboard when there are some ([Shapes copied](#shapes-copied)), else the picture, the rectangle selected alone when there is one; **Cut** the shapes selected; **Paste** puts shapes copied onto the image shown, or makes a tab of an image of the clipboard.
- **A text is set in the fonts of its own language** (`textLangOf`, `textFontOf`): kana is Japanese, hangul Korean, Chinese characters alone of the language the editor is in; the language is kept with the text (`lang`), so it is drawn alike whatever the editor's language later. A text of one language is never patched from the fonts of another ([Words](#words)).
- **Delete the saved file** (*File*, the menu of *Save*, the right click on a tab) takes the file a capture was saved to away (the Recycle Bin, on Windows) and keeps the capture ([scap_core.md](scap_core.md#deleting-the-file)): the status bar says *File deleted* with where it was, the line at the bottom offers *Save it again*, and Save writes it there. Greyed out, with why, while it is not saved or its file is gone already. A recording's file too (the tab then says where it was).
- **The toolbar's Save button asks where** (*Save as*); Save itself is Ctrl+S and the first entry of the button's menu, which also holds *Save all*, *Keep the drawing editable in saved PNGs* (checked: `save.isEditKept`, [scap_core.md](scap_core.md#a-drawing-kept-in-its-file)), *Show in folder*, *Delete the saved file* and *Forget* ([scap_core.md](scap_core.md#forget)).
- **The trashbin is a button of the toolbar** (*Trashbin*, between Paste and Settings), the count of what waits in it on its icon (the kit's `ToolRibbon` `badge`); also *Tab › Trashbin…* and the right click on a tab.
- **A file dropped on the window opens as a tab** (the window tells the page `scap:drop`; any number at once), as *File › Open* does ([scap_core.md](scap_core.md#a-file-opened)): a file a tab holds shows that tab, a closed one reopened; what is no PNG, JPEG or BMP, or is broken, is said and makes no tab. While files are held over the window, a dashed frame says *Let go to open as tabs*.
- **Keep the editor in sight while capturing** (*Capture*, the menu of the screenshot button; a command a key can run): a checked entry, the setting `capture.isWindowHidden` the other way, written at once: screenshots of the app itself.
- **Save** writes the picture into the save folder under the name of the capture (or asks where, each time, when a person set so); **Save as…** always asks. A capture saved once goes on being saved where it is.

<a id="shapes-selected"></a>

### Shapes selected

**A press on a shape selects it alone; Ctrl or Shift + a press adds it or takes it out; a drag on one of them moves them all** (one step to undo); a press without a drag on one of many selects it alone. Each is framed. Delete removes them, Ctrl+X cuts them, Ctrl+C copies them, Ctrl+D (*Edit › Select nothing*) lets go of them and of the rectangle selected; a tab shown, an undo, a tool taken let go too.

**Handles stand on the box of what is selected** (one box around several, framed): dragged, the shapes are made larger or smaller with the box, **their lines as thick as they were** (`shapeFit`); Shift on a corner keeps the proportions; a box is never turned over nor made smaller than 4 pixels. A line or an arrow alone has a handle at each end instead (Shift: a step of 45°). **A text alone follows `edit.textResize`**, chosen in the drawing bar (*Text box resized*) and in the settings:

| | handles | what the box does |
| --- | --- | --- |
| **Lines broken** (`wrap`, the default) | on its two sides | its letters keep their size; the width of the box is where its lines break (`w` of the text: between words, before any Chinese, Japanese or Korean character; a word wider than the line stands whole on its own) |
| **Letters scaled** (`scale`) | on its four corners, the proportions kept | its letters grow and shrink with the box, its lines breaking where they did |

A text is measured as the page draws it (`textMeasureSet`: a canvas in its fonts), so its lines break at the same places on the page and in the picture saved. **What the drawing bar chooses applies to the shapes selected** (`styleApply`): their color, line width, text size, text style, shown in the bar while they are selected; a text written is made larger or smaller there too. A number dragged in the bar is one step to undo (`historyPush` with `mergeKey`: changes of one kind less than 0.7 s apart take one step's place).

**Which tool selects is the setting `edit.mode`:**

| mode | a press on a shape |
| --- | --- |
| **Everyday** (`everyday`, the default) | selects it whatever tool is in hand (but the eraser), and a drag moves it; a tool draws where nothing is drawn. Fit for marking a screenshot: a shape just drawn is moved without going to Select |
| **Precise** (`precise`) | with Select alone; any other tool draws wherever it is pressed, over a shape too, as in a professional editor |

<a id="shapes-copied"></a>

### Shapes copied

**Shapes selected are copied as a text on the system's clipboard** (`src/draw/clip.js`): `{ format: "screen-capture.shapes", formatVersion: 1, source: { width, height }, shapeList }` in JSON. So a copy outlives the tab, goes to another tab or another window of the app, and a paste takes whatever was copied last, a picture of another program included.

- **A paste of shapes lands where they were** on the image shown: the same place on another capture of the same screen. **Over the very shapes it came from it steps 16 pixels down and right**, again at each paste. Shapes standing out of a smaller image are moved inside it as a whole. They get new ids and are selected.
- **What is read is checked shape by shape** (`clipRead`): a clipboard is written by anyone; a shape is taken only as the app draws it, what it does not know of it is dropped.
- The window puts a text on the clipboard and reads it back (`shell/clipboard/copyText`, `shell/clipboard/text`); a browser through `navigator.clipboard`.

<a id="the-eraser"></a>

### The eraser

`src/draw/erase.js` (pure): `eraseStep(shapeList, from, to, { size, mode, idNew })` answers the shapes after the eraser went from one place to the next. The canvas calls it at every move of the pointer and keeps what it answers as what is drawn; letting go writes the list once (`annotationSet`): **one drag is one step to undo**. With the eraser in hand the bar of the tools holds what the eraser has instead of the colors: what it removes (`store.eraseMode`) and its size (`store.style.eraser`: its diameter, in the pixels of the image).

| mode | what a drag does |
| --- | --- |
| **Part of a line** (`part`, the default) | a line is cut where the eraser passes, and what is left of it are shapes of their own: a pen into pens, a line into lines, a rectangle or an ellipse into pens (its outline, no longer closed), an arrow into lines and an arrow for the rest that still holds the head. **A text and a highlighted area are not lines: they are left as they are**, and a drag that passed over one and erased nothing says so, with a button to the other mode |
| **Whole shape** (`shape`) | a shape the eraser touches is removed whole, a text and a highlighted area too |

- **What the eraser covers between two moves is a capsule** (every point no farther than its radius from the way it went, the places the pointer was at between two moves included): a fast drag leaves no gap.
- **A line is cut across its whole width wherever the eraser touches it.** Its middle line is cut where it comes nearer to the way of the eraser than the eraser's radius and half the line's width, so the round end of what is left touches the eraser's edge and never reaches into what was erased. A rest shorter than its line is thick is dropped; the first rest keeps the id of the shape it was cut from.
- **The head of an arrow is one thing**: touched, it is gone and what is left of the arrow are lines; not touched, it stays an arrow with the rest of its line that still reaches it.
- **What is not touched costs nothing**: a shape whose rectangle (kept by the shape) the eraser is not in is skipped, a stretch of a line wholly at one side of the eraser is not looked at closer; a list no shape of which was touched is answered as it is, and a shape not touched is the same object in the list answered, so the canvas is drawn again only at a move that erased something, and then only the shapes it changed. The circle under the pointer is moved without the canvas being drawn again. `tests/erase.test.mjs` holds 2000 moves over a pen of 20000 points under a second and a half (a third of a millisecond a move on the machine it was written on).

<a id="resize"></a><a id="a-recording"></a>A recording's tab (`RecordView`) plays the video where it stands and names its file (*Open*, *Show in folder*): a recording is its file, the tab changes nothing of it.

<a id="the-settings"></a>

## The settings

`src/view/SettingsDialog.jsx`: one dialog of one size, a tab a subject (*Saving*, *Capture*, *Recording*, *Keys*, *General*). **Nothing is written while it is typed**: what was changed is a draft, written once by *Save* (greyed out, with why, while nothing changed or a key is given to two commands).

- A key of the config is drawn from its declaration (`core/src/config.rs`): a switch, a choice side by side, a number dragged or typed, a text; its label at the left with what it means under it, its value at the right.
- **The file name format** is typed with what it gives now under it, **what was read as a token marked**, and the tokens as chips that put themselves in at the caret (`name/explain`). A format that does not parse says why under the field.
- The zone is chosen among the zone of the machine, UTC, the distances from UTC and every zone by name, searched where the list opens.
- The keys: [scap_impl_hotkey.md](scap_impl_hotkey.md#the-settings).

<a id="choosing-a-rectangle"></a>

## Choosing a rectangle

`overlay.html` (`src/overlay/main.js`), one window a screen, as large as the screen. The window tells it which frozen screen to show (`scap:overlay`: `{ token, mode, screen, file }`); it draws the screen on a canvas of the screen's own pixels, says it is ready (`overlay_ready`: the window is shown only then, so nothing flashes), and from then on: the lines through the pointer, a magnifier beside it with the place of the pixel under it, everything but the rectangle dragged dimmed, the size of the rectangle beside it. **Letting go takes the rectangle** (`overlay_done`); a press without a drag chooses nothing; Escape or the right button gives up (`overlay_cancel`). A rectangle is chosen on one screen.

<a id="a-recording-edited"></a>

## A recording edited

*Edit* (the toolbar, *View › Edit the video*) is a mode, as *Draw* is for a picture: on a recording's tab, a panel under the video (`VideoEditPanel` of `src/view/RecordView.jsx`); the video's own controls are hidden (a press on it plays or stops it). **A timeline** (the kit's `TimelineBar`): a ruler of times over a track, the range kept between two handles (blue brackets outside it), a red pointer where the video stands. **Dragging a handle shows the video at it** (the start: its first frame; the end: the last frame kept, half a frame before it); pressing or dragging anywhere else on the bar moves the pointer (scrubbing). The key frames are marks along the track (*Key frame* under the mouse; a gif's every frame, *Frame*), drawn strong when the handles snap to them and faint otherwise, never hidden. **Zoomed** by Ctrl + the wheel (a pinch) around the mouse, or by its buttons (−, +, the whole span), scrolled sideways by the wheel once zoomed, the view following the pointer while it plays; deep enough that a frame is 60 px wide. Under it: ⏮ (the pointer to the start of the range), ▶/⏸ (from the pointer), ⏭ (to the last frame kept), the time; *Begin here*, *End here* (from the pointer: lossless, the key frame at or before it, at or after it), *Play the range* (from its start, stopping at its end), *The whole video*. **Lossless** (a checkbox, on by default): the cut is made at key frames, nothing encoded again, so the handles snap to the borders and the range is moved to them when it is turned on; off, the cut is to the frame and encoded again. Greyed with why when the video cannot be cut so. *Remove the sound*: only a lossless cut of a video with sound keeps it; otherwise greyed, saying why. The range, its length and the whole. *Save* writes the range over the file (the file as it was into the Recycle Bin), *Save as new file…* asks where and binds the recording to it; both are greyed while the whole video is kept with its sound; what is said after says where a lossless cut was made. **What the edit keeps is kept with the recording as it changes** (`videoEdit`, a moment after the last change: the range, lossless or not, the sound removed): it is there again when the tab or the app is opened again, until it is applied or the recording is let go of (released, forgotten). A gif is drawn a frame at a time on a canvas while it is edited (the kit's `AnimatedImage`, its frames from the borders the core read), driven by the same code as a video. How a video is cut: [scap_impl.md](scap_impl.md#a-video-edited).

<a id="a-recording-going"></a>

## A recording going

`record.html` (`src/record/main.js`), two small windows of the area ([scap_impl_window.md](scap_impl_window.md#a-recording)): the frame (`?frame=1`: a dashed line just outside the rectangle, an edge around it that moves it, and before it records eight handles that pull its edges and corners) and the bar under it. **Ready**: the grip ✥, its size, *Cancel*, *Start*. **Recording**: the grip, how long it has recorded, *Pause*, *Stop*. The bar alone is dragged by its body. Neither is in the video: the window keeps them out of what is read of the screen.

<a id="words"></a>

## Words

Every text is written in English where it is drawn, `t(text, values)`, and said in Japanese and Chinese by `src/i18n-ja.js` and `src/i18n-zh.js`, keyed by the English text; the words the components of the kit draw themselves are the kit's (`JA_COMPONENTS`, `ZH_COMPONENTS`). The language is the one set (`app.language`, by the button of the menu bar or the settings), else the system's. The tray says its commands in the language of the editor (the page hands the window its words). What the core refuses is said in English as the core says it ([TODO](scap_impl_TODO.md)); what it answers to be shown (the entries of a file of settings, its notes) comes as kinds and values, which the page words.

**The fonts follow the language shown** (`themeLanguageSet` of the kit's theme, `@react-comp-misc/mui/README.md#the-language-shown`): the `lang` of the page and the fonts of its Chinese and Japanese characters. A Chinese text set in a Japanese font takes the characters Japanese lacks (编 辑 请 关 闭 该) from another font, of other strokes and weight: on Windows the words of a Chinese editor looked patched. A value of a setting is said in words by `src/value-word.js` (the settings and the import alike).

<a id="a-file-of-the-settings"></a>

## A file of the settings

**Export… and Import… stand at the top of the settings** (greyed out, with why, while a change is not saved: a file holds what is saved), and in the menu *File*. Export asks where (the save folder, `ScreenCapture-settings_{time}.yaml`) and writes; Import asks for a file and shows what it would change before anything changes (`ImportDialog`): the file, the version that wrote it and when, what the core noted of it, **Restore** or **Merge** side by side with what each does, and a table of what would change (the value now and after, taken, back to the default, or left out and why). The model: [scap_core.md](scap_core.md#the-settings-file).

## Tests

```sh
cd app && npm run test:frontend
```

`frontend/tests/`: the shapes (`shape.test.mjs`: outlined and plain text, the fonts of a text's language), shapes on the clipboard (`clip.test.mjs`: read back, checked, pasted where they were or a step aside, inside a smaller image), the eraser in its two modes over every kind of shape (`erase.test.mjs`), the keys read as the core reads them and the map of a person's own keys built from what the settings want (`hotkey.test.mjs`), every word of the pages translated (`i18n.test.mjs`: the texts are found where they are written, in the pages, the commands and the keys of the config; the kit's words have their Chinese as they have their Japanese). A test run by node alone resolves the names the pages import by through `alias-register.mjs`.

**A change of the pages is looked at**: `launch-dev scap-app` serves the editor in a browser over the core's dev server and a stand-in screen, where a headless browser drives it; the windows themselves are looked at on the Windows machine ([scap_impl_build.md](scap_impl_build.md#looking-at-the-windows-build)).
