//! A stand-in for the screens of a machine whose screens are not read (capture/mod.rs): one screen of
//! 1600 x 900 drawn from its coordinates, with a mark that moves with the clock so a recording of it
//! has something happening. For developing the pages and testing the core; never in a delivered
//! Windows build unless SCAP_CAPTURE_STAND_IN is set.

use super::{Frame, Rect, Screen};

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 900;

pub fn screen_list() -> Vec<Screen> {
    vec![Screen { id: "1".into(), name: "Stand-in screen".into(), rect: Rect::new(0, 0, WIDTH, HEIGHT), scale: 1.0, is_primary: true }]
}

pub fn window_front_rect() -> Rect {
    Rect::new(240, 140, 880, 560)
}

pub fn pointer_position() -> (i32, i32) {
    (800, 450)
}

fn pixel_at(x: i32, y: i32, tick: i32) -> [u8; 3] {
    // outside the screen: black
    if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
        return [0, 0, 0];
    }
    // a top strip in red, so what is up is known (the rows of a video are not turned over)
    if y < 24 {
        return [214, 48, 49];
    }
    // the window in front: a white sheet with a blue head and grey lines of text
    let window = window_front_rect();
    if window.contains(x, y) {
        let (inner_x, inner_y) = (x - window.x, y - window.y);
        if inner_y < 36 {
            return [38, 110, 196];
        }
        if inner_x > 40 && inner_x < window.width as i32 - 40 && inner_y > 70 && (inner_y - 70) % 28 < 10 && inner_x < 40 + ((inner_y * 37) % 600) + 160 {
            return [150, 156, 166];
        }
        return [252, 252, 252];
    }
    // a mark that moves a step with every tick
    let mark_x = 60 + (tick * 16).rem_euclid(WIDTH as i32 - 180);
    if x >= mark_x && x < mark_x + 60 && y >= 800 && y < 860 {
        return [240, 180, 30];
    }
    // the desk: a slow gradient with a grid of 100
    if x % 100 == 0 || y % 100 == 0 {
        return [96, 112, 132];
    }
    [(60 + x * 80 / WIDTH as i32) as u8, (96 + y * 70 / HEIGHT as i32) as u8, 150]
}

pub fn grab(rect: &Rect, with_pointer: bool) -> Frame {
    let tick = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_millis()).unwrap_or(0) / 100 % 100_000) as i32;
    let (pointer_x, pointer_y) = pointer_position();
    let mut bgra = Vec::with_capacity(rect.width as usize * rect.height as usize * 4);
    for row in 0..rect.height as i32 {
        for column in 0..rect.width as i32 {
            let (x, y) = (rect.x + column, rect.y + row);
            let mut pixel = pixel_at(x, y, tick);
            // the pointer: a small black triangle
            if with_pointer && x >= pointer_x && y >= pointer_y && x - pointer_x < 14 && y - pointer_y < 20 && (x - pointer_x) * 20 <= (y - pointer_y) * 14 {
                pixel = [20, 20, 20];
            }
            bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
    }
    Frame { width: rect.width, height: rect.height, bgra }
}
