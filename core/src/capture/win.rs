//! The screens of Windows read through GDI (capture/mod.rs): the screens the system lists, a
//! rectangle of the desktop copied (BitBlt of the screen, what is drawn over it included), the pointer
//! drawn over the copy, the frame of the window in front.
//!
//! The process says it reads physical pixels (per-monitor DPI awareness) before anything is asked:
//! every number here is a pixel of a screen, whatever the scaling of each screen.

use std::ffi::c_void;
use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, HDC, HGDIOBJ, HMONITOR,
    MONITORINFO, MONITORINFOEXW, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetCursorPos, GetForegroundWindow, GetIconInfo, GetWindowRect, HICON, ICONINFO, IsIconic};
use windows::core::BOOL;

use super::{Frame, Rect, Screen};
use crate::error::{Result, external, not_found};

static DPI_ONCE: Once = Once::new();

/// asked once, before the first number is read; refused (and harmless) when the window already said so
fn dpi_aware() {
    DPI_ONCE.call_once(|| unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

unsafe extern "system" fn monitor_each(monitor: HMONITOR, _dc: HDC, _rect: *mut RECT, param: LPARAM) -> BOOL {
    let list = unsafe { &mut *(param.0 as *mut Vec<HMONITOR>) };
    list.push(monitor);
    BOOL(1)
}

pub fn screen_list() -> Result<Vec<Screen>> {
    dpi_aware();
    let mut monitor_list: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(monitor_each), LPARAM(&mut monitor_list as *mut Vec<HMONITOR> as isize));
    }
    let mut out = Vec::new();
    for monitor in monitor_list {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) }.as_bool() {
            continue;
        }
        let area = info.monitorInfo.rcMonitor;
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        let device: String = String::from_utf16_lossy(&info.szDevice).trim_end_matches('\0').to_string();
        out.push(Screen {
            id: String::new(),
            name: device.trim_start_matches("\\\\.\\").to_string(),
            rect: Rect::new(area.left, area.top, (area.right - area.left).max(0) as u32, (area.bottom - area.top).max(0) as u32),
            scale: f64::from(dpi_x) / 96.0,
            // MONITORINFOF_PRIMARY
            is_primary: info.monitorInfo.dwFlags & 1 != 0,
        });
    }
    // the primary screen first, then left to right, top to bottom: a number that stays the same
    out.sort_by_key(|screen| (!screen.is_primary, screen.rect.x, screen.rect.y));
    for (index, screen) in out.iter_mut().enumerate() {
        screen.id = (index + 1).to_string();
    }
    if out.is_empty() {
        return Err(external("the system lists no screen"));
    }
    Ok(out)
}

pub fn grab(rect: &Rect, with_pointer: bool) -> Result<Frame> {
    dpi_aware();
    let (width, height) = (rect.width as i32, rect.height as i32);
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err(external("the screen could not be opened"));
        }
        let memory_dc = CreateCompatibleDC(Some(screen_dc));
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // negative: the rows from the top
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(Some(screen_dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) if !bits.is_null() => bitmap,
            _ => {
                let _ = DeleteDC(memory_dc);
                ReleaseDC(None, screen_dc);
                return Err(external(format!("no room for {width} x {height} pixels of the screen")));
            }
        };
        let before = SelectObject(memory_dc, HGDIOBJ(bitmap.0));
        let copied = BitBlt(memory_dc, 0, 0, width, height, Some(screen_dc), rect.x, rect.y, SRCCOPY | CAPTUREBLT);
        if copied.is_ok() && with_pointer {
            pointer_draw(memory_dc, rect);
        }
        let length = width as usize * height as usize * 4;
        let mut bgra = vec![0u8; length];
        std::ptr::copy_nonoverlapping(bits as *const u8, bgra.as_mut_ptr(), length);
        SelectObject(memory_dc, before);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(memory_dc);
        ReleaseDC(None, screen_dc);
        if let Err(error) = copied {
            return Err(external(format!("the screen could not be read: {error}")));
        }
        // what GDI leaves in the fourth byte means nothing: every pixel is opaque
        for pixel in bgra.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        Ok(Frame { width: rect.width, height: rect.height, bgra })
    }
}

/// the pointer as it is shown now, drawn where it is over the copy
unsafe fn pointer_draw(memory_dc: HDC, rect: &Rect) {
    unsafe {
        let mut info = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut info).is_err() || info.flags.0 & CURSOR_SHOWING.0 == 0 || info.hCursor.is_invalid() {
            return;
        }
        let icon = HICON(info.hCursor.0);
        let mut icon_info = ICONINFO::default();
        let (mut spot_x, mut spot_y) = (0, 0);
        if GetIconInfo(icon, &mut icon_info).is_ok() {
            spot_x = icon_info.xHotspot as i32;
            spot_y = icon_info.yHotspot as i32;
            if !icon_info.hbmMask.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(icon_info.hbmMask.0));
            }
            if !icon_info.hbmColor.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(icon_info.hbmColor.0));
            }
        }
        let _ = DrawIconEx(memory_dc, info.ptScreenPos.x - spot_x - rect.x, info.ptScreenPos.y - spot_y - rect.y, icon, 0, 0, 0, None, DI_NORMAL);
    }
}

pub fn window_front_rect() -> Result<Rect> {
    dpi_aware();
    unsafe {
        let window: HWND = GetForegroundWindow();
        if window.is_invalid() || IsIconic(window).as_bool() {
            return Err(not_found("no window is in front"));
        }
        let mut area = RECT::default();
        // the frame as it is seen: the window's own rectangle holds its shadow too
        if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, &mut area as *mut RECT as *mut c_void, std::mem::size_of::<RECT>() as u32).is_err() && GetWindowRect(window, &mut area).is_err() {
            return Err(external("the window in front could not be measured"));
        }
        if area.right <= area.left || area.bottom <= area.top {
            return Err(not_found("the window in front has no size"));
        }
        Ok(Rect::new(area.left, area.top, (area.right - area.left) as u32, (area.bottom - area.top) as u32))
    }
}

pub fn pointer_position() -> (i32, i32) {
    dpi_aware();
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
    }
    (point.x, point.y)
}

/// a window of the app shown and hidden at once, without the fading the system gives a window: a
/// window hidden for a capture is gone from the screen the moment it is hidden
pub fn window_ring(handle: isize, width: u32, height: u32, margin: u32) {
    use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, RGN_DIFF, SetWindowRgn};
    let (width, height, margin) = (width as i32, height as i32, margin as i32);
    unsafe {
        let outer = CreateRectRgn(0, 0, width, height);
        let inner = CreateRectRgn(margin, margin, (width - margin).max(margin), (height - margin).max(margin));
        let _ = CombineRgn(Some(outer), Some(outer), Some(inner), RGN_DIFF);
        let _ = DeleteObject(HGDIOBJ(inner.0));
        // the system owns the region from now on
        let _ = SetWindowRgn(HWND(handle as *mut c_void), Some(outer), true);
    }
}

/// the window system of Tauri shows a window made hidden with SW_SHOW, which takes the focus
pub fn window_show_behind_focus(handle: isize) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
    unsafe {
        let _ = ShowWindow(HWND(handle as *mut c_void), SW_SHOWNOACTIVATE);
    }
}

pub fn mouse_left_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn window_plain(handle: isize) {
    let disabled = BOOL(1);
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(handle as *mut c_void), DWMWA_TRANSITIONS_FORCEDISABLED, &disabled as *const BOOL as *const c_void, std::mem::size_of::<BOOL>() as u32);
    }
}
