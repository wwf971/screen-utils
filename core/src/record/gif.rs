//! A recording written as an animated GIF (record/mod.rs): every frame its own 256 colors, shown for
//! the time until the next one was read.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use super::Encoder;
use crate::capture::Frame;
use crate::error::{Result, external, invalid};

pub(crate) struct GifEncoder {
    encoder: gif::Encoder<BufWriter<File>>,
    width: u16,
    height: u16,
    /// the frame read last, written when the next one says how long it was shown
    held: Option<(Vec<u8>, u64)>,
}

impl GifEncoder {
    pub fn new(path: &Path, width: u32, height: u32) -> Result<GifEncoder> {
        if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
            return Err(invalid("a gif is at most 65535 pixels wide and high"));
        }
        let file = File::create(path).map_err(|error| external(format!("{} could not be written: {error}", path.display())))?;
        let mut encoder = gif::Encoder::new(BufWriter::new(file), width as u16, height as u16, &[]).map_err(|error| external(format!("the gif could not be begun: {error}")))?;
        encoder.set_repeat(gif::Repeat::Infinite).map_err(|error| external(format!("the gif could not be begun: {error}")))?;
        Ok(GifEncoder { encoder, width: width as u16, height: height as u16, held: None })
    }

    fn held_write(&mut self, until_ms: u64) -> Result<()> {
        let Some((mut rgba, time_ms)) = self.held.take() else { return Ok(()) };
        // the palette of a frame is found fast rather than best: frames are written while they are read
        let mut frame = gif::Frame::from_rgba_speed(self.width, self.height, &mut rgba, 12);
        // a delay is hundredths of a second, never 0 (a viewer would rush it)
        frame.delay = (until_ms.saturating_sub(time_ms) / 10).clamp(2, 6000) as u16;
        self.encoder.write_frame(&frame).map_err(|error| external(format!("the gif could not be written: {error}")))
    }
}

impl Encoder for GifEncoder {
    fn frame(&mut self, frame: &Frame, time_ms: u64) -> Result<()> {
        self.held_write(time_ms)?;
        self.held = Some((frame.rgba(), time_ms));
        Ok(())
    }

    fn finish(mut self: Box<Self>, time_ms: u64) -> Result<()> {
        self.held_write(time_ms)
    }
}
