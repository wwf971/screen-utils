//! A recording written as an mp4 of H.264 by Media Foundation, the encoder Windows carries
//! (record/mod.rs): a sink writer takes the frames as they were read (32 bits a pixel, rows from the
//! top) and turns them into the colors and the stream of the video itself, with the hardware encoder
//! of the machine when it has one. Made and used on the recording thread alone.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSinkWriter, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
    MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SINK_WRITER_DISABLE_THROTTLING, MF_VERSION, MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample, MFCreateSinkWriterFromURL, MFMediaType_Video,
    MFSTARTUP_FULL, MFShutdown, MFStartup, MFVideoFormat_H264, MFVideoFormat_RGB32, MFVideoInterlace_Progressive,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::PCWSTR;

use super::Encoder;
use crate::capture::Frame;
use crate::error::{Result, external};

pub(crate) struct Mp4Encoder {
    writer: Option<IMFSinkWriter>,
    stream: u32,
    width: u32,
    height: u32,
    /// the length of a frame in the video's own unit (100 ns)
    step: i64,
    last_time: i64,
    is_com_begun: bool,
}

fn fail(what: &str, error: windows::core::Error) -> crate::error::Error {
    external(format!("the video encoder of Windows refused ({what}): {error}"))
}

impl Mp4Encoder {
    pub fn new(path: &Path, width: u32, height: u32, fps: u32, bitrate_mbps: f64) -> Result<Mp4Encoder> {
        // by the size of the picture when not said: what a screen holds is sharp edges and flat areas
        let bitrate = if bitrate_mbps > 0.0 { (bitrate_mbps * 1_000_000.0) as u32 } else { ((f64::from(width) * f64::from(height) * f64::from(fps) * 0.12) as u32).clamp(1_500_000, 40_000_000) };
        let path_wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let is_com_begun = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|error| fail("start", error))?;
            let mut encoder = Mp4Encoder { writer: None, stream: 0, width, height, step: 10_000_000 / i64::from(fps), last_time: -1, is_com_begun };
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 2).map_err(|error| fail("attributes", error))?;
            let attributes = attributes.ok_or_else(|| external("the video encoder of Windows gave no attributes"))?;
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(|error| fail("attributes", error))?;
            // the frames come at the pace they are read: the writer never waits to slow its source
            attributes.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1).map_err(|error| fail("attributes", error))?;
            let writer = MFCreateSinkWriterFromURL(PCWSTR(path_wide.as_ptr()), None, &attributes).map_err(|error| fail("the file", error))?;

            let size = (u64::from(width) << 32) | u64::from(height);
            let rate = (u64::from(fps) << 32) | 1;
            let out_type = MFCreateMediaType().map_err(|error| fail("the video", error))?;
            out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|error| fail("the video", error))?;
            out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|error| fail("the video", error))?;
            out_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(|error| fail("the video", error))?;
            out_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|error| fail("the video", error))?;
            out_type.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(|error| fail("the video", error))?;
            out_type.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(|error| fail("the video", error))?;
            out_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(|error| fail("the video", error))?;
            let stream = writer.AddStream(&out_type).map_err(|error| fail("the video", error))?;

            let in_type = MFCreateMediaType().map_err(|error| fail("the frames", error))?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|error| fail("the frames", error))?;
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|error| fail("the frames", error))?;
            in_type.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|error| fail("the frames", error))?;
            // a positive stride: the rows from the top, as they are read
            in_type.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4).map_err(|error| fail("the frames", error))?;
            in_type.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(|error| fail("the frames", error))?;
            in_type.SetUINT64(&MF_MT_FRAME_RATE, rate).map_err(|error| fail("the frames", error))?;
            in_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(|error| fail("the frames", error))?;
            writer.SetInputMediaType(stream, &in_type, None).map_err(|error| fail("the frames", error))?;
            writer.BeginWriting().map_err(|error| fail("begin", error))?;
            encoder.writer = Some(writer);
            encoder.stream = stream;
            Ok(encoder)
        }
    }
}

impl Encoder for Mp4Encoder {
    fn frame(&mut self, frame: &Frame, time_ms: u64) -> Result<()> {
        let Some(writer) = &self.writer else { return Err(external("the video is closed")) };
        if frame.width != self.width || frame.height != self.height {
            return Err(external("a frame of another size than the video"));
        }
        // a time later than the frame before it, whatever the clock said
        let time = (time_ms as i64 * 10_000).max(self.last_time + 1);
        self.last_time = time;
        let length = frame.bgra.len() as u32;
        unsafe {
            let buffer = MFCreateMemoryBuffer(length).map_err(|error| fail("a frame", error))?;
            let mut data: *mut u8 = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None).map_err(|error| fail("a frame", error))?;
            std::ptr::copy_nonoverlapping(frame.bgra.as_ptr(), data, length as usize);
            buffer.Unlock().map_err(|error| fail("a frame", error))?;
            buffer.SetCurrentLength(length).map_err(|error| fail("a frame", error))?;
            let sample = MFCreateSample().map_err(|error| fail("a frame", error))?;
            sample.AddBuffer(&buffer).map_err(|error| fail("a frame", error))?;
            sample.SetSampleTime(time).map_err(|error| fail("a frame", error))?;
            sample.SetSampleDuration(self.step).map_err(|error| fail("a frame", error))?;
            writer.WriteSample(self.stream, &sample).map_err(|error| fail("a frame", error))?;
        }
        Ok(())
    }

    fn finish(mut self: Box<Self>, _time_ms: u64) -> Result<()> {
        let Some(writer) = self.writer.take() else { return Ok(()) };
        unsafe { writer.Finalize() }.map_err(|error| fail("the end", error))
    }
}

impl Drop for Mp4Encoder {
    fn drop(&mut self) {
        self.writer = None;
        unsafe {
            let _ = MFShutdown();
            if self.is_com_begun {
                CoUninitialize();
            }
        }
    }
}
