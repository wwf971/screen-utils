//! The core of Screen Capture (doc/scap_core.md): every capability of the app, with no window.
//!
//! ```text
//! capture       the screens read: which there are, the pixels of a rectangle, the window in front
//! image_ops     pixels written as PNG / JPEG / BMP, read back, cut, scaled
//! record        a rectangle recorded as a video (mp4 on Windows, gif anywhere)
//! name_format   the format of the name a capture is saved under, in a zone
//! hotkey        keyboard maps in react-doc's grammar; which bindings are system-wide
//! settings_file what a person set, written into a file and read back by any later version
//! folder        the folders a capture is sent to: gone through, the places a person starts from
//! file_search   a folder found by its name through File Search, another program (its local api)
//! ```

pub mod api;
pub mod capture;
pub mod command;
pub mod config;
pub mod data_dir;
pub mod edit_file;
pub mod error;
pub mod file_search;
pub mod folder;
pub mod hotkey;
pub mod image_ops;
pub mod name_format;
pub mod process;
pub mod record;
pub mod session;
pub mod settings_file;
pub mod store;
pub mod trash;
