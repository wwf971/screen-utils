<!-- The pages of Screen Capture: the editor (its lines, the canvas, what is drawn over an image, the settings), the frozen screen a rectangle is chosen on, the bar of a recording, the words. Parent document: scap_impl.md -->

# The pages

Four pages (`app/frontend/`: `index.html`, `overlay.html`, `countdown.html`, `record.html`), built by vite into the windows. The editor is React with react-comp-misc's Material UI kit; the small pages are plain script, there the moment they are needed.

<a id="the-editor"></a>

## The editor

The window of a classic desktop program, every line of it a general component of the kit; `src/view/App.jsx` says what they hold.

```text
┌ MenuBar ──────────────────────────────────────────────────────────────┐
│ File  Capture  Edit  View  Tab   ↶ ↷                      文A English ⌄│   every entry a command, its key at its right; the language
├ ToolRibbon ───────────────────────────────────────────────────────────┤
│ Open  Save▾  Send to │ Rectangle▾  Record │ Zoom in  Zoom out  Table  100%▾ │ Draw │   an icon over its word; what finds no room: »
│ Resize  Crop  Mosaic▾ │ Copy  Paste │ Settings                        │
├ the tools of drawing (while Draw is on) ──────────────────────────────┤
│ ↖ □ ○ ─ ↗ ✎ ◌ ▬ T ◇ │ colors ▦ ⊘ │ Fill▾ │ line width │ mosaic size │ … │   the eraser in hand: what it removes, its size
├ TabStrip ─────────────────────────────────────────────────────────────┤
│ ◆ 20261212_02252200+09 ×  │  20261212_02260311+09 ×  │ …        ◀ ▶   │   ◆: it holds something no file holds
├ the place of the tab shown ───────────────────────────────────────────┤
│              the image on a grey ground (EditorCanvas)                │   a recording: its video (RecordView)
├ StatusBar ────────────────────────────────────────────────────────────┤
│ 7 / 11 │ Size: 2274 x 555 │ Zoom: 100% │ where it is saved │ taken at │
└───────────────────────────────────────────────────────────────────────┘
```

- **The drawing bar and the bar of the compress mode wrap**: too narrow a window, they go on to a second line (and more) instead of scrolling sideways, breaking between groups (the tools; what a press on a drawing does; the colors and the fill; a word and its field) and never inside one.
- **The language** is the kit's `LanguageButton` at the right end of the menu bar (English, 简体中文, 日本語, the one shown ticked): a choice is the setting `app.language`, written at once. The settings say it too, with *System* beside them.
- **A control is a command** (`src/command.js`, [scap_impl_hotkey.md](scap_impl_hotkey.md#commands)): an entry of a menu and a button of the toolbar name one, show the key bound to it now, and are greyed out with the reason while it cannot be run (`commandWhyNot`).
- **A tab** is named by its capture (the name it is saved under), marked while it holds something no file holds, closed by its cross or the middle button, dragged to another place, with a menu on a right click (rename it; close it, the others, all; reopen the closed tab; show its file). **Its name is typed on the tab itself** (*Rename* of its menu, *Tab › Rename*, `F2`, a double click on it: the kit's `TabStrip` `onRename` / `renameAskId`, its field the kit's `RenameField`): Enter or leaving the field renames the capture and its file ([scap_core.md](scap_core.md#renaming)), Escape gives it up; refused (a file of that name is there), the tab takes its name back and the line at the bottom says why. *Tab › Closed tabs* lists what can still be reopened, by name.
- <a id="the-menu-of-a-capture"></a>**A right click on a tab, its image or its video opens the menu of the capture** (`menuEntryList`): on the image, Copy and Paste first; then Save, Save as, *Rename*, Show in folder, Copy the path, *Delete the saved file*; then Close, *Release*, close the others, all; reopen a closed tab, the trash. An entry that cannot be used now is greyed and says why under the pointer. **The browser's own menu** (back, reload, save as, print) never opens: the page takes the right click everywhere but where something is typed.
- **The trashbin** (`TrashDialog`, *Trashbin* of the toolbar, *Tab › Trashbin…*, the line after a release): each capture with its picture, its name and size, when it was released, how long it still waits; *Restore*, *Delete for good*; *Empty the trashbin* asks first ([scap_core.md](scap_core.md#release-and-the-trash)).
- **The data folder** (`DataDirDialog`, the settings): a questionnaire of four steps, the folder typed or chosen and read as it will be (what it holds said), what it starts with, what becomes of the data left, what will be done; the last step is the window's, greyed in a browser with why ([scap_core.md](scap_core.md#the-data-folder)).
- **The status bar** says which tab of how many, the size of the image, the zoom, the rectangle selected, a recording going, where the capture was saved (a press shows the file in its folder), when it was taken, with its zone.
- **What happened is said in a line at the bottom left** (a file saved, with *Show in folder*; what an api refused), never in a dialog to press away.

<a id="the-store"></a>**The store** (`src/store.js`): the session as the core keeps it, the config, the keys, and what is of the page alone (the tool in hand, the zoom of each tab, the rectangle selected, what can be undone). **The core is the truth of the tabs**: every change of them is an api whose answer is the session after it; the window tells the page a capture taken by a key of the system (`scap:session`), and the page reads the session again whenever it comes back into sight.

<a id="a-session-applied"></a>**The session of an answer is applied to the one held, never put in its place** (`sessionSet`): a tab, a closed tab, a capture of the trashbin stays the object it is, and of it only the keys that differ are changed; a list is another list only when what it holds, or its order, is another; what a capture holds below its own keys (its shapes, where it was saved) is taken whole when it differs, never changed inside. So an answer that changes nothing draws nothing, and one that changes a tab draws that tab: with a hundred tabs open, every answer used to draw the whole editor again (the session a new object, every tab with it). A tab of the line (`TabStrip` of the kit) is drawn again only when what it shows changed, so showing another tab draws two tabs. **A tab is shown at once and kept by the core after** (`tabActivate`); tabs gone through quickly are answered one after the other, and while an activation is on its way an answer to something asked before it does not show the earlier tab again. Measured with the session of a person (91 tabs, 2026-12-22): the page's own work for a tab shown fell from 35 ms to 12, checked by a script walking the editor in a browser over a copy of that data folder (tabs shown, gone through quickly, drawn on, undone, renamed, dragged, closed, a capture taken).

<a id="the-canvas"></a>

## The canvas

`src/view/EditorCanvas.jsx`: the image of the tab shown at its zoom on the grey ground, the shapes over it as SVG in the pixels of the image, the rectangle selected with its handles. **A zoom of 1 is a pixel of the image on a pixel of the screen**, whatever the scaling of the screen; a tab opens at 1, or with its whole image in sight when the image is larger than the place. Ctrl + wheel zooms.

| tool | on the image |
| --- | --- |
| Select | a drag selects a rectangle (cut to it, copy it); a drag inside it moves it, its eight handles resize it; a press on a shape selects it ([Shapes selected](#shapes-selected)); Delete removes what is selected; Escape, Ctrl+D let go |
| Rectangle, Ellipse, Line, Arrow, Pen, Highlighter | a drag draws it, in the color and the width of the bar, a rectangle and an ellipse with its fill ([Fills and mosaics](#fills-and-mosaics)); Shift keeps a rectangle square and a line at a step of 45°. In everyday editing a press on a shape selects it instead. **Draw turned on puts the pen in hand**; turned off, Select |
| Lasso | **a shape of any outline drawn by hand** (`lasso`: its points kept as a pen's). Its start is marked by a ring while it is drawn; once the line went away and comes back nearer than 24 page pixels the ring fills, and **nearer than 8 it is closed there and then**, the drawing done: an area, showing its fill. **Let go anywhere else, it stays an open line**, keeping the fill of the bar without showing it. A lasso of no line is followed by a dashed line while it is drawn; let go open, it would show nothing, so it is not kept and the line at the bottom says how to close it |
| Pen | **a line drawn by hand is a smooth curve** (`isSmooth`, `pathOf`): every place the pointer was at is read (the coalesced events of a move), kept to a tenth of a pixel, never rounded to whole pixels, those less than a pixel of the screen from the last one left out (the jitter of a hand), and drawn as a curve through the middles of its stretches. What the eraser leaves of it is a curve too; what it leaves of a rectangle or an ellipse keeps straight stretches and its corners |
| Text | a press opens a field where the text will stand, drawn as it will be (its style, its fonts): **Enter or Escape keeps it** (Escape leaves the typing; it never drops what was typed), Shift+Enter breaks the line; a text emptied is not kept. **Outlined** (the default: a wide white edge and a soft shadow, read over any picture) or **Plain**. **A double click on a text types it again** where it stands, in its own size and style (emptied, it is removed) |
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
- **A file dropped on the window opens as a tab** (the window tells the page `scap:drop`; any number at once), as *File › Open* does ([scap_core.md](scap_core.md#a-file-opened)): a file a tab holds shows that tab, a closed one reopened; what is no PNG, JPEG, WebP or BMP, or is broken, is said and makes no tab. While files are held over the window, a dashed frame says *Let go to open as tabs*.
- <a id="a-delay"></a>**The delay before a screenshot** (`capture.delaySeconds`; *Capture › Delay*, the menu of the screenshot button, the tray, the settings): *No delay*, those the core offers (3, 5, 10 s: `delayList` of `app/info`), *Custom delay…* (`DelayDialog`: 1 to 3600 s), the one set ticked. While one is set, the toolbar's button wears it (*5 s*). While a screenshot waits, `countdown.html` (`src/countdown/main.js`) says how long is left, with *Now* and *Cancel* ([scap_impl_window.md](scap_impl_window.md#a-screenshot-after-a-delay)). In a browser the wait is made with no countdown shown.
- **Keep the editor in sight while capturing** (*Capture*, the menu of the screenshot button; a command a key can run): a checked entry, the setting `capture.isWindowHidden` the other way, written at once: screenshots of the app itself.
- **Save** writes the picture into the save folder under the name of the capture (or asks where, each time, when a person set so); **Save as…** always asks. A capture saved once goes on being saved where it is.

<a id="fills-and-mosaics"></a>

### Fills and mosaics

**A shape has two paints, its line (`color`) and, for an area, its fill (`fill`)**, each a color or one of two that are no color: **mosaic** (the picture under it in blocks) and **none**. The bar chooses both with the kit's `ColorSwatches`: the line's swatches side by side (the colors, *Mosaic*, *No line*), the fill behind a small button (*Fill*: *No fill*, the default, the colors, *Mosaic*). What they choose applies to the shapes selected as the other styles do.

| | line | fill |
| --- | --- | --- |
| a color | as before | a rectangle, an ellipse or a closed lasso filled with it (an open lasso keeps it, not shown) |
| **Mosaic** | the line made of the picture's blocks: a pen of mosaic is a brush that makes coarse what it passes over | the area made of the picture's blocks |
| **None** | only for an area showing its fill (greyed, with why, otherwise); a tool drawing no area takes the first color back | the default |

- **A mosaic** is the image of the capture made coarse (`draw/mosaic.js`): each block of *Mosaic size* pixels (`mosaicSize` of the shape; 2 to 100, 12 at first; shown in the bar while a mosaic is chosen or selected) is the average of what it holds, the blocks counted from the image's top left corner, so two mosaics of one size stand on one grid. It is made of the image alone, never of other shapes. Drawn as a pattern of the SVG (`mosaicDefs`: the blocks as a PNG of one pixel a block, as large as the image, its pixels kept square), the same function for the page and for the picture saved; until the blocks are made the shape is grey. Scaled with its image (*Resize*), a mosaic keeps its coarseness over the picture.
- A highlighter is a color seen through: no mosaic, no none (it takes yellow).
- **What is done to the rectangle selected** (Select, a drag over the image): **the toolbar's *Mosaic*** makes a rectangle of mosaic exactly over it, no line; its menu, and *Edit › On the selection*, also *Cover the selection with the color* (a rectangle filled with the color of the bar, black when that is no color), *Frame the selection* (a rectangle around it in the color and width of the bar), *Highlight the selection*, then *Crop to the selection* and *Copy the selection*. Each is a command (`edit/mosaic`, `edit/cover`, `edit/frame`, `edit/highlight`) a key can be given; greyed, with why, while no rectangle is selected. The shape made is selected and the rectangle let go, so its mosaic size or color is changed at once.
- **A PNG keeping its drawing keeps the picture under it** (`save.isEditKept`): saving one that holds a mosaic or a fill says that what they hide is in the file too.

<a id="shapes-selected"></a>

### Shapes selected

**A press on a shape selects it alone; Ctrl or Shift + a press adds it or takes it out; a drag on one of them moves them all** (one step to undo); a press without a drag on one of many selects it alone. Each is framed. Delete removes them, Ctrl+X cuts them, Ctrl+C copies them, Ctrl+D (*Edit › Select nothing*) lets go of them and of the rectangle selected; a tab shown, an undo, a tool taken let go too.

**Handles stand on the box of what is selected** (one box around several, framed): dragged, the shapes are made larger or smaller with the box, **their lines as thick as they were** (`shapeFit`); Shift on a corner keeps the proportions; a box is never turned over nor made smaller than 4 pixels. A line or an arrow alone has a handle at each end instead (Shift: a step of 45°). **A text alone follows `edit.textResize`**, chosen in the drawing bar (*Text box resized*) and in the settings:

| | handles | what the box does |
| --- | --- | --- |
| **Lines broken** (`wrap`, the default) | on its two sides | its letters keep their size; the width of the box is where its lines break (`w` of the text: between words, before any Chinese, Japanese or Korean character; a word wider than the line stands whole on its own) |
| **Letters scaled** (`scale`) | on its four corners, the proportions kept | its letters grow and shrink with the box, its lines breaking where they did |

A text is measured as the page draws it (`textMeasureSet`: a canvas in its fonts), so its lines break at the same places on the page and in the picture saved. **The line width is a number with decimals** (`LINE_WIDTH` of `draw/shape.js`: 0.1 to 40, kept to two decimals as typed, 1.25; − + and a drag move it by 0.5: the kit's `NumberField` `precision` and `step`); a shape scaled with its image keeps its width to two decimals. **What the drawing bar chooses applies to the shapes selected** (`styleApply`): their color, line width, text size, text style, shown in the bar while they are selected; a text written is made larger or smaller there too. A number dragged in the bar is one step to undo (`historyPush` with `mergeKey`: changes of one kind less than 0.7 s apart take one step's place).

**Which tool selects is the setting `edit.mode`**, switched in the drawing bar right after the tools (*Pressing a drawing*: **Selects it** | **Draws**, both in sight; `edit/pressMode` switches it by a key a person binds) as in the settings. **A press finds a drawing on it or within 5 pixels of the screen beyond its line**, whatever the zoom (the invisible line over a drawing, `hitReach` of `shapeBody`, is made of those pixels at the zoom shown):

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
| **Part of a line** (`part`, the default) | a line is cut where the eraser passes, and what is left of it are shapes of their own: a pen into pens, a line into lines, a rectangle, an ellipse or a lasso into pens (its outline, no longer closed), an arrow into lines and an arrow for the rest that still holds the head. **A text, a highlighted area and a filled area (a mosaic too) are not lines: they are left as they are**, and a drag that passed over one and erased nothing says so, with a button to the other mode |
| **Whole shape** (`shape`) | a shape the eraser touches is removed whole, a text and a highlighted area too; a filled area anywhere inside it |

- **What the eraser covers between two moves is a capsule** (every point no farther than its radius from the way it went, the places the pointer was at between two moves included): a fast drag leaves no gap.
- **A line is cut across its whole width wherever the eraser touches it.** Its middle line is cut where it comes nearer to the way of the eraser than the eraser's radius and half the line's width, so the round end of what is left touches the eraser's edge and never reaches into what was erased. A rest shorter than its line is thick is dropped; the first rest keeps the id of the shape it was cut from.
- **The head of an arrow is one thing**: touched, it is gone and what is left of the arrow are lines; not touched, it stays an arrow with the rest of its line that still reaches it.
- **What is not touched costs nothing**: a shape whose rectangle (kept by the shape) the eraser is not in is skipped, a stretch of a line wholly at one side of the eraser is not looked at closer; a list no shape of which was touched is answered as it is, and a shape not touched is the same object in the list answered, so the canvas is drawn again only at a move that erased something, and then only the shapes it changed. The circle under the pointer is moved without the canvas being drawn again. `tests/erase.test.mjs` holds 2000 moves over a pen of 20000 points under a second and a half (a third of a millisecond a move on the machine it was written on).

<a id="resize"></a><a id="a-recording"></a>A recording's tab (`RecordView`) plays the video where it stands and names its file (*Open*, *Show in folder*): a recording is its file, the tab changes nothing of it.

<a id="a-whiteboard"></a>

## A whiteboard

`src/view/WhiteboardDialog.jsx` (the kit's `FormDialog`; [scap_core.md](scap_core.md#a-whiteboard)): the size taken from a list (`SelectField`: this screen, the usual sizes, the tab shown, *Its own size*) or typed (width x height, `NumberField`s; the list follows what is typed), the ground (the kit's `ColorSwatches`), the grid (None, Dots, Lines, its spacing), and a picture of what it will be beside them (its proportions, ground and grid). *Make it* makes the tab (`whiteboardMake`), greyed with why past 64 million pixels. What was chosen stays for the next one while the editor is open.

<a id="compressed"></a>

## Compressed

`src/view/CompressView.jsx` in the place of the canvas while the mode is on (the ways and levels: `src/compress.js`, pure; the making: `src/compress-make.js`), [scap_core.md](scap_core.md#compressed):

```text
├ the bar ───────────────────────────────────────────────────────────────────────┤
│ [JPEG|WebP|PNG, fewer colors]  Scale [100% 75% 67% 50% 33% 25%]  Quality [ 80 ]   Original: 1.2 MB (its file) · 2560 x 1440 │
├ the strip ─────────────────────────────────────────────────────────────────────┤
│ [Quality 95 | 420 KB | 35% of the original] [Quality 90 …] … [Quality 20 …]       │   a level typed stands among them
├ the view ──────────────────────────────────────────────────────────────────────┤
│ [JPEG · Quality 60 · 210 KB]  the candidate chosen, as large as the original     │   Space held: the original, same place
├ the foot ──────────────────────────────────────────────────────────────────────┤
│ JPEG · Quality 60 · 2560 x 1440 · 210 KB · 18% of the original  [Original] [Save in place] [Save as a new image…] [Close] │
```

- **The candidates are made one at a time, the one chosen first**, then the original's PNG when no file says its size, then the rest of the strip (`compressMakerOf`): JPEG and WebP by `canvas.toBlob` (the browser's encoders, WebView2's on Windows), a PNG of fewer colors by the core (`image/encode`, `image_ops::png_palette_encode`). A scale is drawn once by the browser's best filter and shared by every way. What was made is kept while the mode stays on the picture; a candidate not made yet says *Making…* and the view keeps the one before until it is.
- **The view shows a candidate as large as the original** at the zoom of the tab (the zoom of the toolbar, Ctrl + the wheel; from 200 % its pixels are drawn square), so a level, a way or a scale changed shows the same place; it is dragged around. **Space held, or *Original* held, shows the original there**; ← → the level before and after.
- *Save in place* says under the pointer what it will do (written over, or `name.png` becoming `name.jpg` and the old file into the Recycle Bin); greyed with why while the candidate is being made. *Save as a new image…* asks where (beside the capture's file, `name_{level}.{ext}`). Either leaves the mode, said at the bottom with *Show in folder*. Escape (and *Close*, the button again) leaves it too; a tool taken puts the canvas back.

<a id="sent-to-a-folder"></a>

## Sent to a folder

`src/view/SendDialog.jsx` ([scap_core.md](scap_core.md#sent-to-a-folder)): the captures sent to a folder (moved or copied there), a questionnaire of the kit (`StepDialog`) of one step, or two when files of the same name are there.

```text
┌ Send to a folder ─────────────────────────────────────────────────────┐
│ ▬▬▬▬▬▬▬▬▬ 1 Where ▬▬▬▬▬▬▬▬▬   2 Same names (only when there are)       │
│ Where should 20261216_02252200+09 be sent?                            │
│ [Move|Copy]  its file goes to the folder, and the tab follows it      │   only when one of them has a file
│ ┌ FolderPick (the kit) ──────────────────────────────────────────────┐ │
│ │ 🔍 a folder by its name (File Search)                              │ │   searching: the folders found
│ │ Sent to lately · Folders (save folder, desktop…) · Drives          │ │   nothing typed: the places
│ │ ← Back to the search  ↑  C:\ › Users › me › Pictures               │ │   in a folder: its path, its folders
│ │ Folder chosen  📁 C:\Users\me\Pictures                             │ │
│ └────────────────────────────────────────────────────────────────────┘ │
│ Cancel                                                   Back   [Send] │
└───────────────────────────────────────────────────────────────────────┘
```

- **The folder is found by its name or gone to** (the kit's `FolderPick`): words typed search File Search for folders (`folder/search`); a folder found, or a place, opens it, its folders listed (`folder/list`) and its path a step a click (a long one scrolled to its end); **a new folder is made where one is** (*New folder*: its name typed in place, `folder/make`; a name a file name cannot be, or one taken there, is refused and said) and gone into at once; *Back to the search* keeps the words and what was found. **The folder gone into is the one chosen**, said at the foot. File Search out of reach: the field says why, and offers *Start File Search* when the app saw where it runs from.
- **What sending there would do is read as the folder or the mode changes** (`capture/send/plan`): what is already there is said under the panel and left out; the last button, *Send*, is greyed with why while no folder is chosen or nothing can be sent there.
- **The words**: what this does is *sending* (English *Send to…*, Chinese 发送, Japanese 送る); Move and Copy say how it is sent.
- **Files of the same name** (the kit's `FileClashList`): the second step, each pair side by side (what comes: the capture's picture, its name, its size in pixels, *Not saved yet* / *Changed since it was saved*; what is there: its picture, its size, when it changed), Replace / Keep both / Skip for each and for all, *Keep both* chosen at first, the name it would take said under it.
- Done (`sendRun`): a capture at a time (`capture/send`, a picture written handed in as it is seen); what happened said once at the bottom, with *Show in folder*.

<a id="the-table-of-captures"></a>

## The table of captures

`src/view/CaptureTable.jsx` (*View › Captures as a table*, *Table* of the toolbar; `view/table`): the captures open as a table in the place of the tab shown, a row a tab in the order of the tabs (the kit's `VirtualTable`): its name (◆ when it holds what no file holds), picture or recording, its size, when it was taken, its file. **Rows are selected as a file manager selects them** (a click, Ctrl, Shift, the arrows, Ctrl+A); *Send to a folder…* sends them all (the dialog above), *Close the tabs* closes them; both stand above the table and in the menu of a right click. A double click or Enter shows the capture's tab and puts the table away, as a press on a tab does. While the table is shown, *Send to* sends the rows selected; the other commands act on the tab marked in the strip.

<a id="the-settings"></a>

## The settings

`src/view/SettingsDialog.jsx`: one dialog of one size, a tab a subject (*Saving*, *Capture*, *Recording*, *Keys*, *General*). **Nothing is written while it is typed**: what was changed is a draft, written once by *Save* (greyed out, with why, while nothing changed or a key is given to two commands).

- A key of the config is drawn from its declaration (`core/src/config.rs`): a switch, a choice side by side, a number dragged or typed, a text; its label at the left with what it means under it, its value at the right.
- **The file name format** is typed with what it gives now under it, **what was read as a token marked**, and the tokens as chips that put themselves in at the caret (`name/explain`). A format that does not parse says why under the field.
- The zone is chosen among the zone of the machine, UTC, the distances from UTC and every zone by name, searched where the list opens.
- The keys: [scap_impl_hotkey.md](scap_impl_hotkey.md#the-settings).

<a id="choosing-a-rectangle"></a>

## Choosing a rectangle

`overlay.html` (`src/overlay/main.js`), **one window over every screen** (the rectangle holding them), so **a rectangle is dragged across screens**. The window tells it what to show (`scap:overlay`: `{ token, mode, desktop, screenList: [{ id, rect, scale, file }] }`); it draws each frozen screen where it stands on a canvas of the desktop's own pixels (what no screen covers black), says it is ready (`overlay_ready`: the window is shown only then, so nothing flashes), and from then on, on a second canvas over it: the lines through the pointer across every screen, a magnifier beside it with the place of the pixel under it, everything but the rectangle dragged dimmed, the size of the rectangle beside it. **What stands beside the pointer is kept on the screen it is on and sized in that screen's points**, so a screen of another scaling shows it as large as its own windows. **Letting go takes the rectangle** (`overlay_done`, in the pixels of the desktop); a press without a drag chooses nothing; Escape or the right button gives up (`overlay_cancel`).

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

`frontend/tests/`: the compress mode's levels and names (`compress.test.mjs`), the shapes (`shape.test.mjs`: outlined and plain text, the fonts of a text's language), fills, mosaics and the lasso (`paint.test.mjs`: an area shows its fill and an open lasso does not, no line for a filled area alone, a closed curve, the patterns of a mosaic and its blocks averaged, the eraser leaving a filled area whole, a lasso cut, paints copied), shapes on the clipboard (`clip.test.mjs`: read back, checked, pasted where they were or a step aside, inside a smaller image), the eraser in its two modes over every kind of shape (`erase.test.mjs`), the keys read as the core reads them and the map of a person's own keys built from what the settings want (`hotkey.test.mjs`), every word of the pages translated (`i18n.test.mjs`: the texts are found where they are written, in the pages, the commands and the keys of the config; the kit's words have their Chinese as they have their Japanese). A test run by node alone resolves the names the pages import by through `alias-register.mjs`.

**A change of the pages is looked at**: `launch-dev scap-app` serves the editor in a browser over the core's dev server and a stand-in screen, where a headless browser drives it; the windows themselves are looked at on the Windows machine ([scap_impl_build.md](scap_impl_build.md#looking-at-the-windows-build)).
