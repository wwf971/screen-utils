//! The screens read (doc/scap_impl.md#the-screens): which screens there are, the pixels of a rectangle of
//! them, where the window in front stands. Everything is in **physical pixels of the virtual
//! desktop**: the screens side by side as the system arranges them, the primary one at (0, 0).
//!
//! Read from the system on Windows (GDI: `win.rs`). Elsewhere a stand-in is drawn (`stand_in.rs`):
//! the pages and the rest of the core are developed on any machine, the reading of real screens is
//! of Windows alone for now (doc/scap_impl_TODO.md).

use serde_json::{Value, json};

use crate::error::{Result, invalid};

mod stand_in;
#[cfg(windows)]
mod win;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect { x, y, width, height }
    }

    pub fn view(&self) -> Value {
        json!({ "x": self.x, "y": self.y, "width": self.width, "height": self.height })
    }

    /// `{ x, y, width, height }`; a rectangle holding no pixel is refused
    pub fn of(said: &Value) -> Result<Rect> {
        let number = |key: &str| said.get(key).and_then(Value::as_f64).map(|value| value.round() as i64);
        match (number("x"), number("y"), number("width"), number("height")) {
            (Some(x), Some(y), Some(width), Some(height)) if width > 0 && height > 0 && width <= 100_000 && height <= 100_000 => Ok(Rect::new(x as i32, y as i32, width as u32, height as u32)),
            _ => Err(invalid("a rectangle is { x, y, width, height } holding at least one pixel")),
        }
    }

    pub fn right(&self) -> i32 {
        self.x + self.width as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height as i32
    }

    /// the part of it inside another; None when they share no pixel
    pub fn clip(&self, within: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(within.x), self.y.max(within.y));
        let (right, bottom) = (self.right().min(within.right()), self.bottom().min(within.bottom()));
        (right > x && bottom > y).then(|| Rect::new(x, y, (right - x) as u32, (bottom - y) as u32))
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
}

#[derive(Debug, Clone)]
pub struct Screen {
    /// its place among the screens, as the system lists them: "1", "2"
    pub id: String,
    pub name: String,
    pub rect: Rect,
    /// how many physical pixels a point of the system is on it (1.5 at 150 %)
    pub scale: f64,
    pub is_primary: bool,
}

impl Screen {
    pub fn view(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "rect": self.rect.view(), "scale": self.scale, "isPrimary": self.is_primary })
    }
}

/// pixels read: rows from the top, four bytes a pixel
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// B, G, R, 255 (as the system hands them, and as a video encoder takes them)
    pub bgra: Vec<u8>,
}

impl Frame {
    pub fn rgba(&self) -> Vec<u8> {
        let mut out = self.bgra.clone();
        for pixel in out.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        out
    }

    pub fn from_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Frame {
        for pixel in rgba.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        Frame { width, height, bgra: rgba }
    }
}

/// whether the screens are read from the system here (false: a stand-in is drawn)
pub fn is_real() -> bool {
    cfg!(windows) && std::env::var_os("SCAP_CAPTURE_STAND_IN").is_none()
}

pub fn screen_list() -> Result<Vec<Screen>> {
    #[cfg(windows)]
    if is_real() {
        return win::screen_list();
    }
    Ok(stand_in::screen_list())
}

/// the pixels of a rectangle of the virtual desktop, the pointer drawn over them when asked
pub fn grab(rect: &Rect, with_pointer: bool) -> Result<Frame> {
    #[cfg(windows)]
    if is_real() {
        return win::grab(rect, with_pointer);
    }
    Ok(stand_in::grab(rect, with_pointer))
}

/// where the window in front stands (its frame as it is seen, without its shadow)
pub fn window_front_rect() -> Result<Rect> {
    #[cfg(windows)]
    if is_real() {
        return win::window_front_rect();
    }
    Ok(stand_in::window_front_rect())
}

/// where the pointer is
pub fn pointer_position() -> (i32, i32) {
    #[cfg(windows)]
    if is_real() {
        return win::pointer_position();
    }
    stand_in::pointer_position()
}

/// a window of the app (by the handle the system gives it) shown and hidden at once, without the
/// fading of the system: hidden for a capture, it is off the screen before the screen is read
pub fn window_plain(handle: isize) {
    #[cfg(windows)]
    win::window_plain(handle);
    #[cfg(not(windows))]
    let _ = handle;
}

/// A window of the app shown without being made the one in front: the menus open in another program stay
/// open, and the window in front stays the one it was. Whether it was shown so (Windows alone)
pub fn window_show_behind_focus(handle: isize) -> bool {
    #[cfg(windows)]
    win::window_show_behind_focus(handle);
    #[cfg(not(windows))]
    let _ = handle;
    cfg!(windows)
}

/// A window of the app made a ring: only its edge, `margin` wide, is the window, so what is pressed inside
/// it reaches the windows under it (the frame of a recording, its handles on the edge). Windows alone;
/// elsewhere the window stays whole.
pub fn window_ring(handle: isize, width: u32, height: u32, margin: u32) {
    #[cfg(windows)]
    win::window_ring(handle, width, height, margin);
    #[cfg(not(windows))]
    let _ = (handle, width, height, margin);
}

/// whether the left button of the mouse is held down now (Windows; elsewhere: unknown, None)
pub fn mouse_left_down() -> Option<bool> {
    #[cfg(windows)]
    return Some(win::mouse_left_down());
    #[cfg(not(windows))]
    None
}

/// the screen holding a point, else the primary one, else the first
pub fn screen_at(screen_list: &[Screen], x: i32, y: i32) -> Option<&Screen> {
    screen_list.iter().find(|screen| screen.rect.contains(x, y)).or_else(|| screen_list.iter().find(|screen| screen.is_primary)).or_else(|| screen_list.first())
}

/// the rectangle holding every screen
pub fn desktop_rect(screen_list: &[Screen]) -> Rect {
    let x = screen_list.iter().map(|screen| screen.rect.x).min().unwrap_or(0);
    let y = screen_list.iter().map(|screen| screen.rect.y).min().unwrap_or(0);
    let right = screen_list.iter().map(|screen| screen.rect.right()).max().unwrap_or(0);
    let bottom = screen_list.iter().map(|screen| screen.rect.bottom()).max().unwrap_or(0);
    Rect::new(x, y, (right - x).max(0) as u32, (bottom - y).max(0) as u32)
}
