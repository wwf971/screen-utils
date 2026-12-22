//! What a person can ask the app to do, each a command with a name (doc/scap_impl_hotkey.md#commands):
//! the menus, the toolbar, the tray and the keys all run these, and a key is bound to one by its
//! name. A command says whether it may be a key of the whole system (`isGlobalAllowed`): those are
//! run by the window whatever program has the focus; the others act on what the editor shows.

use serde_json::{Value, json};

pub struct Command {
    pub api: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub is_global_allowed: bool,
}

const fn command(api: &'static str, group: &'static str, title: &'static str, is_global_allowed: bool) -> Command {
    Command { api, group, title, is_global_allowed }
}

pub const COMMAND_LIST: &[Command] = &[
    command("capture/region", "Capture", "Capture a rectangle", true),
    command("capture/screen", "Capture", "Capture the screen", true),
    command("capture/window", "Capture", "Capture the window in front", true),
    command("capture/repeat", "Capture", "Capture the last rectangle again", true),
    command("capture/delay", "Capture", "Delay before a screenshot…", false),
    command("capture/editorKept", "Capture", "Keep the editor in sight while capturing", false),
    command("record/toggle", "Record", "Record a rectangle / stop recording", true),
    command("record/pause", "Record", "Pause or go on recording", true),
    command("window/show", "Window", "Show the editor", true),
    command("file/open", "File", "Open an image…", false),
    command("file/new", "File", "New whiteboard…", false),
    command("file/save", "File", "Save", false),
    command("file/saveAs", "File", "Save as…", false),
    command("file/saveAll", "File", "Save all", false),
    command("file/reveal", "File", "Show in folder", false),
    command("file/send", "File", "Send to a folder…", false),
    command("file/delete", "File", "Delete the saved file", false),
    command("file/forget", "File", "Forget", false),
    command("edit/undo", "Edit", "Undo", false),
    command("edit/redo", "Edit", "Redo", false),
    command("edit/copy", "Edit", "Copy the shapes selected, else the image", false),
    command("edit/cut", "Edit", "Cut the shapes selected", false),
    command("edit/paste", "Edit", "Paste shapes onto the image, or an image as a new tab", false),
    command("edit/delete", "Edit", "Delete what is selected", false),
    command("edit/deselect", "Edit", "Select nothing", false),
    command("edit/crop", "Edit", "Crop to the selection", false),
    command("edit/mosaic", "Edit", "Mosaic the selection", false),
    command("edit/cover", "Edit", "Cover the selection with the color", false),
    command("edit/frame", "Edit", "Frame the selection", false),
    command("edit/highlight", "Edit", "Highlight the selection", false),
    command("edit/resize", "Edit", "Resize…", false),
    command("edit/pressMode", "Edit", "A press on a drawing: select it, or draw (switch)", false),
    command("tab/close", "Tab", "Close the tab", false),
    command("tab/closeOthers", "Tab", "Close the other tabs", false),
    command("tab/closeAll", "Tab", "Close all tabs", false),
    command("tab/release", "Tab", "Release the tab", false),
    command("tab/rename", "Tab", "Rename the tab and its file", false),
    command("tab/trash", "Tab", "Trashbin…", false),
    command("tab/restore", "Tab", "Reopen the closed tab", false),
    command("tab/next", "Tab", "Next tab", false),
    command("tab/previous", "Tab", "Previous tab", false),
    command("view/zoomIn", "View", "Zoom in", false),
    command("view/zoomOut", "View", "Zoom out", false),
    command("view/zoomActual", "View", "Zoom 100%", false),
    command("view/zoomFit", "View", "Fit the window", false),
    command("view/table", "View", "Captures as a table", false),
    command("view/compress", "View", "Compress the picture", false),
    command("tool/select", "Tool", "Select", false),
    command("tool/rect", "Tool", "Rectangle", false),
    command("tool/ellipse", "Tool", "Ellipse", false),
    command("tool/line", "Tool", "Line", false),
    command("tool/arrow", "Tool", "Arrow", false),
    command("tool/pen", "Tool", "Pen", false),
    command("tool/lasso", "Tool", "Lasso", false),
    command("tool/highlight", "Tool", "Highlighter", false),
    command("tool/text", "Tool", "Text", false),
    command("tool/erase", "Tool", "Eraser", false),
    command("view/videoEdit", "View", "Edit the video", false),
    command("settings/open", "App", "Settings…", false),
    command("settings/export", "App", "Export the settings…", false),
    command("settings/import", "App", "Import settings…", false),
    command("app/quit", "App", "Quit", false),
];

pub fn command_list_view() -> Vec<Value> {
    COMMAND_LIST.iter().map(|command| json!({ "api": command.api, "group": command.group, "title": command.title, "isGlobalAllowed": command.is_global_allowed })).collect()
}

pub fn command_of(api: &str) -> Option<&'static Command> {
    COMMAND_LIST.iter().find(|command| command.api == api)
}
