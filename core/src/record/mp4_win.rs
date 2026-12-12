//! A recording written as an mp4 of H.264 by Media Foundation, the encoder Windows carries
//! (record/mod.rs): a sink writer takes the frames as they were read (32 bits a pixel, rows from the
//! top) and turns them into the colors and the stream of the video itself, with the hardware encoder
//! of the machine when it has one. Made and used on the recording thread alone.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncMPVGOPSize, IMFAttributes, IMFSinkWriter, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MAX_KEYFRAME_SPACING, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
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
    pub fn new(path: &Path, width: u32, height: u32, fps: u32, bitrate_mbps: f64, key_frame_seconds: f64) -> Result<Mp4Encoder> {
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
            let gop = (key_frame_seconds * f64::from(fps)).round() as u32;
            if gop > 0 {
                out_type.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, gop).ok();
            }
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
            // a key frame every so often (record.keyFrameSeconds): where a cut without encoding may be made
            // (record/trim.rs). An encoder refusing the setting is given the frames without it
            let mut is_set = false;
            if gop > 0 {
                let mut parameters: Option<IMFAttributes> = None;
                if MFCreateAttributes(&mut parameters, 1).is_ok() {
                    if let Some(parameters) = parameters.filter(|parameters| parameters.SetUINT32(&CODECAPI_AVEncMPVGOPSize, gop).is_ok()) {
                        is_set = writer.SetInputMediaType(stream, &in_type, &parameters).is_ok();
                    }
                }
            }
            if !is_set {
                writer.SetInputMediaType(stream, &in_type, None).map_err(|error| fail("the frames", error))?;
            }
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

/// The range `[start_ms, end_ms)` of an mp4 written as another: read by a source reader of Media
/// Foundation (frames of 32 bits a pixel, from the key frame before the range on), the frames of the range
/// handed to the encoder a recording uses, their times from the start of the range. Answers the time
/// kept and how many frames.
pub(crate) fn mp4_trim(input: &Path, output: &Path, start_ms: u64, end_ms: u64, key_frame_seconds: f64) -> Result<(u64, u64)> {
    use windows::Win32::Media::MediaFoundation::{
        MF_MT_FRAME_RATE, MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE, MF_SOURCE_READERF_ENDOFSTREAM,
        MFCreateSourceReaderFromURL, IMFSample,
    };
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Variant::VT_I8;
    let input_wide: Vec<u16> = input.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let is_com_begun = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|error| fail("start", error))?;
        let done = (|| -> Result<(u64, u64)> {
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 1).map_err(|error| fail("attributes", error))?;
            let attributes = attributes.ok_or_else(|| external("the video reader of Windows gave no attributes"))?;
            // frames converted to 32 bits a pixel by the reader itself
            attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(|error| fail("attributes", error))?;
            let reader = MFCreateSourceReaderFromURL(PCWSTR(input_wide.as_ptr()), &attributes).map_err(|error| fail("the file read", error))?;
            let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(|error| fail("the streams", error))?;
            reader.SetStreamSelection(video, true).map_err(|error| fail("the streams", error))?;
            let wanted = MFCreateMediaType().map_err(|error| fail("the frames", error))?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|error| fail("the frames", error))?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|error| fail("the frames", error))?;
            reader.SetCurrentMediaType(video, None, &wanted).map_err(|error| fail("the frames", error))?;
            let current = reader.GetCurrentMediaType(video).map_err(|error| fail("the frames", error))?;
            let size = current.GetUINT64(&MF_MT_FRAME_SIZE).map_err(|error| fail("the size", error))?;
            let (width, height) = ((size >> 32) as u32, (size & 0xffff_ffff) as u32);
            let rate = current.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or((15u64 << 32) | 1);
            let fps = ((rate >> 32) as f64 / ((rate & 0xffff_ffff).max(1)) as f64).round().clamp(1.0, 120.0) as u32;
            // a stride below 0: the rows from the bottom
            let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|value| value as i32).unwrap_or((width * 4) as i32);
            let _ = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION);
            // from the key frame before the start
            let mut position = PROPVARIANT::default();
            (*position.Anonymous.Anonymous).vt = VT_I8;
            (*position.Anonymous.Anonymous).Anonymous.hVal = (start_ms as i64) * 10_000;
            reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &position).map_err(|error| fail("the start", error))?;

            let mut encoder = Mp4Encoder::new(output, width, height, fps, 0.0, key_frame_seconds)?;
            let (start, end) = ((start_ms as i64) * 10_000, (end_ms as i64) * 10_000);
            let (mut count, mut last_ms) = (0u64, 0u64);
            loop {
                let (mut flags, mut time) = (0u32, 0i64);
                let mut sample: Option<IMFSample> = None;
                reader.ReadSample(video, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample)).map_err(|error| fail("a frame read", error))?;
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 || time >= end {
                    break;
                }
                let Some(sample) = sample else { continue };
                if time < start {
                    continue;
                }
                let buffer = sample.ConvertToContiguousBuffer().map_err(|error| fail("a frame read", error))?;
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut length = 0u32;
                buffer.Lock(&mut data, None, Some(&mut length)).map_err(|error| fail("a frame read", error))?;
                let row = (width * 4) as usize;
                let mut bgra = vec![0u8; row * height as usize];
                if (length as usize) >= row * height as usize {
                    let bytes = std::slice::from_raw_parts(data, length as usize);
                    for y in 0..height as usize {
                        let from = if stride < 0 { (height as usize - 1 - y) * row } else { y * row };
                        bgra[y * row..(y + 1) * row].copy_from_slice(&bytes[from..from + row]);
                    }
                }
                let _ = buffer.Unlock();
                let at_ms = ((time - start) / 10_000) as u64;
                let frame = crate::capture::Frame { width, height, bgra };
                encoder.frame(&frame, at_ms)?;
                last_ms = at_ms;
                count += 1;
            }
            let kept_ms = (last_ms + 1000 / u64::from(fps)).min(end_ms - start_ms);
            Box::new(encoder).finish(kept_ms)?;
            Ok((kept_ms, count))
        })();
        let _ = MFShutdown();
        if is_com_begun {
            CoUninitialize();
        }
        done
    }
}
