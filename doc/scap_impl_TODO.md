<!-- What Screen Capture does not do yet, by subject. Parent document: scap_impl.md -->

# TODO

## Taken into another app

**The capture as a module of another app**: an app of this family asking for a screenshot from its own window (a button of its toolbar: the screen frozen, a rectangle chosen, the picture handed back into what the app is editing), without a person going through this editor. What is here is cut for it: the core is a crate with no window (`scap`: the screens read, a rectangle frozen and cut, the name made), every capability an api, and the page choosing a rectangle is one small script. What is missing:

- a way in for an app that is not Rust: the executable run as a helper (`ScreenCapture capture --mode region --out FILE`, answering `{ code, message, data }` where the caller reads it), or the apis over a local socket while the app runs in the tray;
- the overlay as a window the calling app opens itself (a webview of its own showing `overlay.html`), for an app with windows of another kind;
- the editor's canvas (the image, the shapes over it) as a component a page of another app draws.

## Capture

- The real screens are read on Windows alone; macOS and Linux draw a stand-in.
- A rectangle is chosen on one screen: not across two.
- A window or a part of one chosen by pointing at it (the window under the pointer framed); a window scrolled and captured whole; a capture after a delay; a fixed size of rectangle.
- A screen of high dynamic range is read as the system flattens it.

## Recording

- A cut encoded again keeps the frames alone: a video with sound loses it (no recording has sound yet; a lossless cut keeps it). Only recordings are edited: a video file is not opened as a tab.
- A gif is cut by its frames as they are: a gif drawing a frame over the one before (not the app's own) may show wrong at the start of the range.

- The area of a recording is moved and resized by its handles with the pointer of the system; a person at the machine has not tried it yet across two screens of different scalings (built 2026-12-13 without it: the machine was in use).
- An area is not resized while it records (the size of the video is fixed); what lies between two screens of different sizes is recorded black.

- No sound.
- The pointer is drawn as the system shows it; no mark on a click, no keys shown.
- A video is not converted afterwards (cut, it stays mp4 or gif); a gif is 256 colors a frame, each frame its own.
- The bar is not moved back when it was dragged off its screen.

## Editing

- A shape is moved, removed, erased, copied and pasted, not resized or restyled after it is drawn (its color, its width, the style of a text); a text is not typed again.
- Shapes are selected one by one (a press, Ctrl or Shift + a press): not by a rectangle dragged around them, nor all at once (Ctrl+A).
- The style of a text (Outlined, Plain), the colors and the widths are of the page: not kept across a restart.
- The eraser of parts cuts lines alone: a part of a text or of a highlighted area is not erased (they are removed whole, by the eraser of whole shapes). A rectangle or an ellipse it cut is pens from then on, not a rectangle with a gap.
- What the eraser removes and its size are of the page, as the color and the width are: not kept across a restart.
- No blur or pixelation of a part, no numbered steps, no caption strip, no border or shadow of the whole image.
- What can be undone is kept while the editor is open, not across a restart (the versions of the image are kept: only the list is not).
- An image is not rotated or flipped.

## Videos

- A lossless cut ends at a key frame too, even where a video has no B-frames and could end at any frame without encoding (LosslessCut lets the end stand anywhere).
- A lossless cut is of H.264 with AAC sound alone (every recording is H.264 without sound); HEVC, another sound or more than one set of parameters is cut by encoding again.
- The precise cut of an mp4 needs Media Foundation: off Windows (the stand-in, development) only the lossless cut is made. ffmpeg is not carried (some 80 MB, and its own licence): what it would add (any format, frames along the timeline as pictures) is not built.
- No pictures of the frames along the timeline; one range kept, not several segments of a video joined.

## Files

- A drawing is kept in a PNG alone: a JPEG saved keeps none (its pixels are not those saved, and its segments are small), and opens as a plain picture.
- What is dropped on the window opens if it is a picture (PNG, JPEG, BMP): a video dropped is refused, not opened as a recording to trim.
- A shape is not rotated; a text is not given a height of its own (its box is as tall as its lines).

## Keys

- PrintScreen cannot be bound: the grammar of react-doc's keyboard maps has no name for it, and a browser hears it on release alone.
- A chord cannot be typed into the field of the settings (a map file may hold one for a command of the editor).

## The app

- Not started with the system (a switch in the settings; `--hidden` is there for it).
- What the core refuses is said in English, in every language (what it answers to be shown is worded by the page: the entries and notes of a file of settings).
- The tray is English until the editor's page has loaded.
- No installer: one exe, its data beside its folder.
- The workspace is not offered as a portal of a react-doc page (the package `screen-capture` declares the type alone: no mode draws the captures in a doc page).
