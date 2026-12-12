//! A rectangle of the screen recorded as a video (doc/scap_impl.md#recording): a thread reads the
//! rectangle at a steady pace and hands every frame, with the time it was read at, to an encoder
//! writing the file as it goes. Nothing is kept in memory but the frame in hand.
//!
//! ```text
//! mp4   H.264, by the encoder of the system (Windows: Media Foundation, mp4_win.rs)
//! gif   by this crate's own writer (gif.rs): any machine, larger files, 256 colors a frame
//! ```
//!
//! A pause stops the clock of the video with the reading: what was not recorded takes no time in it.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::capture::{self, Frame, Rect};
use crate::error::{Result, conflict, external, invalid};

mod gif;
pub mod trim;
#[cfg(windows)]
mod mp4_win;

pub const FPS_MAX: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordFormat {
    Mp4,
    Gif,
}

impl RecordFormat {
    pub fn of(text: &str) -> Result<RecordFormat> {
        match text {
            "mp4" => Ok(RecordFormat::Mp4),
            "gif" => Ok(RecordFormat::Gif),
            _ => Err(invalid("a recording is written as mp4 or gif")),
        }
    }

    pub fn ext(&self) -> &'static str {
        match self {
            RecordFormat::Mp4 => "mp4",
            RecordFormat::Gif => "gif",
        }
    }

    /// whether this machine can write it
    pub fn is_available(&self) -> bool {
        match self {
            RecordFormat::Mp4 => cfg!(windows),
            RecordFormat::Gif => true,
        }
    }
}

/// the formats a recording can be written in here, the first the one to offer
pub fn format_list() -> Vec<&'static str> {
    [RecordFormat::Mp4, RecordFormat::Gif].iter().filter(|format| format.is_available()).map(RecordFormat::ext).collect()
}

#[derive(Debug, Clone)]
pub struct RecordOption {
    pub rect: Rect,
    pub fps: u32,
    pub with_pointer: bool,
    pub format: RecordFormat,
    pub path: PathBuf,
    /// megabits a second of an mp4 (0: by the size of the rectangle)
    pub bitrate_mbps: f64,
    /// seconds from one key frame of an mp4 to the next, where a cut without encoding may be made (0: as
    /// the encoder chooses)
    pub key_frame_seconds: f64,
}

/// what takes the frames of a recording; made and used by the recording thread alone
pub(crate) trait Encoder {
    /// a frame read `time_ms` after the start of the video
    fn frame(&mut self, frame: &Frame, time_ms: u64) -> Result<()>;
    fn finish(self: Box<Self>, time_ms: u64) -> Result<()>;
}

fn encoder_make(option: &RecordOption, width: u32, height: u32) -> Result<Box<dyn Encoder>> {
    match option.format {
        RecordFormat::Gif => Ok(Box::new(gif::GifEncoder::new(&option.path, width, height)?)),
        #[cfg(windows)]
        RecordFormat::Mp4 => Ok(Box::new(mp4_win::Mp4Encoder::new(&option.path, width, height, option.fps, option.bitrate_mbps, option.key_frame_seconds)?)),
        #[cfg(not(windows))]
        RecordFormat::Mp4 => Err(invalid("an mp4 is written by the encoder of Windows: this machine writes a gif")),
    }
}

#[derive(Default)]
struct Shared {
    /// where the rectangle stands now (its top left on the desktop): moved while it records
    origin: Mutex<(i32, i32)>,
    is_stop: AtomicBool,
    is_paused: AtomicBool,
    frame_count: AtomicU64,
    time_ms: AtomicU64,
    error: Mutex<String>,
}

pub struct Recorder {
    option: RecordOption,
    /// the rectangle as it is recorded: of even width and height for an mp4
    pub rect: Rect,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Recorder {
    /// a recording begun: the file is opened and the first frame read before this answers, so what
    /// cannot be recorded is refused here and not found out at the end
    pub fn start(option: RecordOption) -> Result<Recorder> {
        if option.fps == 0 || option.fps > FPS_MAX {
            return Err(invalid(format!("a recording reads 1 to {FPS_MAX} frames a second")));
        }
        if !option.format.is_available() {
            return Err(invalid(format!("this machine cannot write {}", option.format.ext())));
        }
        // a video of H.264 has an even width and height
        let mut rect = option.rect;
        if option.format == RecordFormat::Mp4 {
            rect.width -= rect.width % 2;
            rect.height -= rect.height % 2;
        }
        if rect.width < 16 || rect.height < 16 {
            return Err(invalid("a recording is at least 16 pixels wide and high"));
        }
        if let Some(dir) = option.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let shared = Arc::new(Shared::default());
        if let Ok(mut origin) = shared.origin.lock() {
            *origin = (rect.x, rect.y);
        }
        let (ready_tell, ready) = std::sync::mpsc::channel::<Result<()>>();
        let (thread_option, thread_shared) = (option.clone(), Arc::clone(&shared));
        let thread = std::thread::Builder::new()
            .name("scap-record".into())
            .spawn(move || record_run(thread_option, rect, thread_shared, ready_tell))
            .map_err(|error| external(format!("the recording could not be started: {error}")))?;
        match ready.recv_timeout(Duration::from_secs(20)) {
            Ok(Ok(())) => Ok(Recorder { option, rect, shared, thread: Some(thread) }),
            Ok(Err(error)) => {
                let _ = thread.join();
                let _ = std::fs::remove_file(&option.path);
                Err(error)
            }
            Err(_) => {
                shared.is_stop.store(true, Ordering::SeqCst);
                Err(external("the recording did not start in time"))
            }
        }
    }

    pub fn pause_set(&self, is_paused: bool) {
        self.shared.is_paused.store(is_paused, Ordering::SeqCst);
    }

    pub fn path(&self) -> &Path {
        &self.option.path
    }

    /// the rectangle moved to another place while it records, its size kept: the next frame is read there
    pub fn move_to(&mut self, x: i32, y: i32) {
        if let Ok(mut origin) = self.shared.origin.lock() {
            *origin = (x, y);
        }
        self.rect = Rect::new(x, y, self.rect.width, self.rect.height);
    }

    pub fn state(&self) -> Value {
        json!({
            "path": self.option.path.to_string_lossy(),
            "format": self.option.format.ext(),
            "rect": self.rect.view(),
            "fps": self.option.fps,
            "isPaused": self.shared.is_paused.load(Ordering::SeqCst),
            "frameCount": self.shared.frame_count.load(Ordering::SeqCst),
            "timeMs": self.shared.time_ms.load(Ordering::SeqCst),
            "error": self.shared.error.lock().map(|error| error.clone()).unwrap_or_default(),
        })
    }

    /// the recording ended and its file closed: `{ path, format, rect, frameCount, timeMs, size }`
    pub fn stop(mut self) -> Result<Value> {
        self.shared.is_stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| external("the recording broke"))?;
        }
        let error = self.shared.error.lock().map(|error| error.clone()).unwrap_or_default();
        if !error.is_empty() {
            return Err(external(error));
        }
        if self.shared.frame_count.load(Ordering::SeqCst) == 0 {
            let _ = std::fs::remove_file(&self.option.path);
            return Err(conflict("nothing was recorded"));
        }
        let mut state = self.state();
        state["size"] = json!(std::fs::metadata(&self.option.path).map(|meta| meta.len()).unwrap_or(0));
        Ok(state)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.shared.is_stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn record_run(option: RecordOption, rect: Rect, shared: Arc<Shared>, ready_tell: std::sync::mpsc::Sender<Result<()>>) {
    let begun = (|| -> Result<(Box<dyn Encoder>, Frame)> {
        let frame = capture::grab(&rect, option.with_pointer)?;
        let encoder = encoder_make(&option, rect.width, rect.height)?;
        Ok((encoder, frame))
    })();
    let (mut encoder, first) = match begun {
        Ok(begun) => {
            let _ = ready_tell.send(Ok(()));
            begun
        }
        Err(error) => {
            let _ = ready_tell.send(Err(error));
            return;
        }
    };
    let fail = |message: String| {
        if let Ok(mut slot) = shared.error.lock() {
            *slot = message;
        }
    };
    let step = Duration::from_micros(1_000_000 / u64::from(option.fps));
    // the clock of the video: the time recorded so far, which a pause does not move
    let mut recorded = Duration::ZERO;
    let mut last = Instant::now();
    let mut frame = Some(first);
    let mut next = Instant::now();
    loop {
        if shared.is_stop.load(Ordering::SeqCst) {
            break;
        }
        if shared.is_paused.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(30));
            last = Instant::now();
            next = last;
            continue;
        }
        let now = Instant::now();
        if now < next {
            std::thread::sleep((next - now).min(Duration::from_millis(15)));
            continue;
        }
        recorded += now - last;
        last = now;
        // where the rectangle stands now: a person may move it while it records
        let now_rect = shared.origin.lock().map(|origin| Rect::new(origin.0, origin.1, rect.width, rect.height)).unwrap_or(rect);
        let read = match frame.take() {
            Some(read) => Ok(read),
            None => capture::grab(&now_rect, option.with_pointer),
        };
        let written = read.and_then(|read| encoder.frame(&read, recorded.as_millis() as u64));
        if let Err(error) = written {
            fail(error.message);
            break;
        }
        shared.frame_count.fetch_add(1, Ordering::SeqCst);
        shared.time_ms.store(recorded.as_millis() as u64, Ordering::SeqCst);
        // the next frame a step after this one was due; a machine too slow for the pace reads as fast as it can
        next = (next + step).max(Instant::now());
    }
    if !shared.is_paused.load(Ordering::SeqCst) {
        recorded += Instant::now() - last;
    }
    shared.time_ms.store(recorded.as_millis() as u64, Ordering::SeqCst);
    if let Err(error) = encoder.finish(recorded.as_millis() as u64) {
        if shared.error.lock().map(|slot| slot.is_empty()).unwrap_or(false) {
            fail(error.message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_is_recorded_from_the_stand_in_screen() {
        if capture::is_real() {
            return;
        }
        let path = std::env::temp_dir().join(format!("scap-record-test-{}.gif", std::process::id()));
        let recorder = Recorder::start(RecordOption { rect: Rect::new(0, 760, 320, 120), fps: 20, with_pointer: false, format: RecordFormat::Gif, path: path.clone(), bitrate_mbps: 0.0, key_frame_seconds: 0.0 }).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        recorder.pause_set(true);
        std::thread::sleep(Duration::from_millis(200));
        let paused_at = recorder.state()["timeMs"].as_u64().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(recorder.state()["timeMs"].as_u64().unwrap(), paused_at, "a pause stops the clock");
        let done = recorder.stop().unwrap();
        assert!(done["frameCount"].as_u64().unwrap() >= 3, "{done}");
        assert!(done["size"].as_u64().unwrap() > 100);
        let _ = std::fs::remove_file(path);
        assert!(Recorder::start(RecordOption { rect: Rect::new(0, 0, 8, 8), fps: 10, with_pointer: false, format: RecordFormat::Gif, path: std::env::temp_dir().join("scap-none.gif"), bitrate_mbps: 0.0, key_frame_seconds: 0.0 }).is_err());
    }
}
