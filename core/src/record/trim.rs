//! A video cut to a range of it (doc/scap_impl.md#a-video-edited): what is kept of a recording, written
//! as a new file. Two ways:
//!
//! - **lossless** (the default): nothing is encoded again, so it is quick and the picture is the same. A
//!   video is a stream of frames, each but the key frames told as a change of the frame before; a cut can
//!   begin only at a key frame, so the range is taken from the key frame at or before its start to the key
//!   frame at or after its end (its *borders*: `video_info` lists them, and the editor snaps its handles to
//!   them). An mp4 of H.264 has its frames copied as they are (its sound too, unless it is left out); a gif
//!   is whole frames, each a border.
//! - **precise**: the range to the frame. A gif keeps its frames of the range as they are, the first and
//!   last shortened to the range; an mp4 is read by Media Foundation (Windows) from the key frame before
//!   the range on and written again by the same encoder a recording uses; its sound is not kept.
//!
//! What is said of a video before it is cut: `video_info` (how long, its frames, its borders, its sound).

use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::{Result, external, invalid};

/// How a range is cut out of a video (`video_trim`)
#[derive(Clone, Copy, Debug)]
pub struct CutOption {
    /// from border to border, nothing encoded again (else to the frame, encoded again)
    pub is_lossless: bool,
    /// the sound of a lossless cut left out (a precise cut never keeps it)
    pub is_sound_removed: bool,
    /// seconds between the key frames of an mp4 encoded again (record.keyFrameSeconds)
    pub key_frame_seconds: f64,
}

/// What a video holds: `{ format, durationMs, hasSound, frameCount, fps, borderList, losslessWhyNot? }`.
/// `borderList`: where a lossless cut may begin or end, in ms from the start (the key frames; the end of
/// the video is one too). `losslessWhyNot`: why this video can be cut only by encoding it again
pub fn video_info(path: &Path) -> Result<Value> {
    let ext = path.extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "gif" => {
            let frame_list = gif_frame_list(path)?;
            let duration_ms = frame_list.last().map_or(0, |(from, length)| from + length);
            let border_list: Vec<u64> = frame_list.iter().map(|(from, _)| *from).collect();
            Ok(json!({
                "format": "gif", "durationMs": duration_ms, "hasSound": false, "frameCount": frame_list.len(),
                "fps": fps_of(frame_list.len(), duration_ms), "borderList": border_list,
            }))
        }
        "mp4" => {
            let mut info = json!({ "format": "mp4", "durationMs": mp4_duration_ms(path).unwrap_or(0), "hasSound": mp4_has_sound(path)?, "borderList": [0] });
            match Mp4Source::open(path) {
                Ok(source) => {
                    let video = source.video();
                    let duration_ms = info["durationMs"].as_u64().filter(|ms| *ms > 0).unwrap_or_else(|| video.end_ms());
                    info["durationMs"] = json!(duration_ms);
                    info["frameCount"] = json!(video.time_list.len());
                    info["fps"] = json!(fps_of(video.time_list.len(), duration_ms));
                    info["borderList"] = json!(video.border_list());
                    if let Err(why) = source.lossless_check() {
                        info["losslessWhyNot"] = json!(why);
                    }
                }
                Err(error) => info["losslessWhyNot"] = json!(error.message),
            }
            Ok(info)
        }
        other => Err(invalid(format!("a video is mp4 or gif, not {other}"))),
    }
}

/// The range `[start_ms, end_ms)` of a video written as another file of the same format: `{ format,
/// timeMs, frameCount, size, startMs, endMs, isLossless }`, `startMs` and `endMs` where the cut was made
/// (a lossless one at the borders around the range)
pub fn video_trim(input: &Path, output: &Path, start_ms: u64, end_ms: u64, option: CutOption) -> Result<Value> {
    if end_ms <= start_ms {
        return Err(invalid("the range kept ends before it begins"));
    }
    let ext = input.extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (start_ms, end_ms) = if option.is_lossless { border_around(&video_info(input)?, start_ms, end_ms) } else { (start_ms, end_ms) };
    let (time_ms, frame_count) = match (ext.as_str(), option.is_lossless) {
        ("gif", _) => gif_trim(input, output, start_ms, end_ms)?,
        ("mp4", true) => Mp4Source::open(input)?.cut(output, start_ms, end_ms, !option.is_sound_removed)?,
        #[cfg(windows)]
        ("mp4", false) => super::mp4_win::mp4_trim(input, output, start_ms, end_ms, option.key_frame_seconds)?,
        #[cfg(not(windows))]
        ("mp4", false) => return Err(invalid("an mp4 is encoded again by Media Foundation, on Windows: cut it without encoding (lossless)")),
        (other, _) => return Err(invalid(format!("a video is mp4 or gif, not {other}"))),
    };
    if frame_count == 0 {
        let _ = std::fs::remove_file(output);
        return Err(invalid("the range holds no frame"));
    }
    let size = std::fs::metadata(output).map(|meta| meta.len()).unwrap_or(0);
    Ok(json!({ "format": ext, "timeMs": time_ms, "frameCount": frame_count, "size": size, "startMs": start_ms, "endMs": end_ms, "isLossless": option.is_lossless }))
}

/// the borders around a range: the last at or before its start, the first at or after its end (else the
/// end of the video)
fn border_around(info: &Value, start_ms: u64, end_ms: u64) -> (u64, u64) {
    let border_list: Vec<u64> = info["borderList"].as_array().map(|list| list.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    let duration_ms = info["durationMs"].as_u64().unwrap_or(end_ms);
    let start = border_list.iter().copied().filter(|ms| *ms <= start_ms).max().unwrap_or(0);
    let end = border_list.iter().copied().filter(|ms| *ms >= end_ms && *ms > start).min().unwrap_or(duration_ms.max(end_ms));
    (start, end)
}

fn fps_of(count: usize, duration_ms: u64) -> f64 {
    if duration_ms == 0 { 0.0 } else { (count as f64 * 1000.0 / duration_ms as f64 * 100.0).round() / 100.0 }
}

fn gif_open(path: &Path) -> Result<gif::Decoder<BufReader<File>>> {
    let file = File::open(path).map_err(|error| external(format!("{} could not be read: {error}", path.display())))?;
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    options.read_info(BufReader::new(file)).map_err(|error| external(format!("{} is no gif: {error}", path.display())))
}

/// the frames of a gif: when each begins and how long it is shown, in ms
fn gif_frame_list(path: &Path) -> Result<Vec<(u64, u64)>> {
    let mut decoder = gif_open(path)?;
    let (mut at_ms, mut list) = (0, Vec::new());
    while let Some(frame) = decoder.read_next_frame().map_err(|error| external(format!("the gif could not be read: {error}")))? {
        let length = u64::from(frame.delay) * 10;
        list.push((at_ms, length));
        at_ms += length;
    }
    Ok(list)
}

fn gif_trim(input: &Path, output: &Path, start_ms: u64, end_ms: u64) -> Result<(u64, u64)> {
    let mut decoder = gif_open(input)?;
    let (width, height) = (decoder.width(), decoder.height());
    let palette = decoder.global_palette().map(<[u8]>::to_vec).unwrap_or_default();
    let file = File::create(output).map_err(|error| external(format!("{} could not be written: {error}", output.display())))?;
    let mut encoder = gif::Encoder::new(BufWriter::new(file), width, height, &palette).map_err(|error| external(format!("the gif could not be begun: {error}")))?;
    encoder.set_repeat(gif::Repeat::Infinite).map_err(|error| external(format!("the gif could not be begun: {error}")))?;
    let (mut at_ms, mut kept_ms, mut count) = (0u64, 0u64, 0u64);
    while let Some(frame) = decoder.read_next_frame().map_err(|error| external(format!("the gif could not be read: {error}")))? {
        let (from, to) = (at_ms, at_ms + u64::from(frame.delay) * 10);
        at_ms = to;
        // the part of this frame's time inside the range
        let (shown_from, shown_to) = (from.max(start_ms), to.min(end_ms));
        if shown_to <= shown_from {
            if from >= end_ms {
                break;
            }
            continue;
        }
        let mut kept = frame.clone();
        kept.delay = ((shown_to - shown_from) / 10).clamp(1, u64::from(u16::MAX)) as u16;
        encoder.write_frame(&kept).map_err(|error| external(format!("the gif could not be written: {error}")))?;
        kept_ms += u64::from(kept.delay) * 10;
        count += 1;
    }
    Ok((kept_ms, count))
}

// ---- an mp4 read without a decoder: its boxes --------------------------------------------------------

/// the boxes at one level, from `from` to `to`: `(kind, start of its content, end)`
fn box_list(file: &mut File, from: u64, to: u64) -> Result<Vec<([u8; 4], u64, u64)>> {
    let mut list = Vec::new();
    let mut at = from;
    while at + 8 <= to {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let mut size = u64::from(u32::from_be_bytes([head[0], head[1], head[2], head[3]]));
        let kind = [head[4], head[5], head[6], head[7]];
        let mut content = at + 8;
        if size == 1 {
            let mut large = [0u8; 8];
            file.read_exact(&mut large)?;
            size = u64::from_be_bytes(large);
            content += 8;
        } else if size == 0 {
            size = to - at;
        }
        if size < 8 || at + size > to {
            break;
        }
        list.push((kind, content, at + size));
        at += size;
    }
    Ok(list)
}

/// whether an mp4 holds a track of sound (a handler `soun` in moov › trak › mdia › hdlr)
pub fn mp4_has_sound(path: &Path) -> Result<bool> {
    let mut file = File::open(path).map_err(|error| external(format!("{} could not be read: {error}", path.display())))?;
    let end = file.metadata()?.len();
    for (kind, from, to) in box_list(&mut file, 0, end)? {
        if &kind != b"moov" {
            continue;
        }
        for (kind, from, to) in box_list(&mut file, from, to)? {
            if &kind != b"trak" {
                continue;
            }
            for (kind, from, to) in box_list(&mut file, from, to)? {
                if &kind != b"mdia" {
                    continue;
                }
                for (kind, from, _) in box_list(&mut file, from, to)? {
                    if &kind == b"hdlr" {
                        // version and flags, pre_defined, then the handler's kind
                        file.seek(SeekFrom::Start(from + 8))?;
                        let mut handler = [0u8; 4];
                        file.read_exact(&mut handler)?;
                        if &handler == b"soun" {
                            return Ok(true);
                        }
                    }
                }
            }
        }
    }
    Ok(false)
}

/// how long an mp4 plays (moov › mvhd)
fn mp4_duration_ms(path: &Path) -> Result<u64> {
    let mut file = File::open(path)?;
    let end = file.metadata()?.len();
    for (kind, from, to) in box_list(&mut file, 0, end)? {
        if &kind != b"moov" {
            continue;
        }
        for (kind, from, _) in box_list(&mut file, from, to)? {
            if &kind != b"mvhd" {
                continue;
            }
            file.seek(SeekFrom::Start(from))?;
            let mut version = [0u8; 4];
            file.read_exact(&mut version)?;
            let (scale, duration) = if version[0] == 1 {
                let mut body = [0u8; 28];
                file.read_exact(&mut body)?;
                (u32::from_be_bytes(body[16..20].try_into().unwrap_or_default()), u64::from_be_bytes(body[20..28].try_into().unwrap_or_default()))
            } else {
                let mut body = [0u8; 16];
                file.read_exact(&mut body)?;
                (u32::from_be_bytes(body[8..12].try_into().unwrap_or_default()), u64::from(u32::from_be_bytes(body[12..16].try_into().unwrap_or_default())))
            };
            if scale > 0 {
                return Ok(duration * 1000 / u64::from(scale));
            }
        }
    }
    Err(invalid("the mp4 says no duration"))
}

// ---- an mp4 cut without being encoded again -----------------------------------------------------------

fn mp4_fail(error: mp4::Error) -> crate::error::Error {
    external(format!("the mp4 could not be read or written: {error}"))
}

/// a track's frames (samples) by their times, in the track's own unit
struct TrackTime {
    id: u32,
    timescale: u32,
    /// in the order they are stored (decoded): `(decoding time, presentation time, is a key frame)`
    time_list: Vec<(u64, i64, bool)>,
    /// the presentation time the track begins at (its first frame shown)
    first: i64,
}

impl TrackTime {
    fn of(track: &mp4::Mp4Track) -> TrackTime {
        let stbl = &track.trak.mdia.minf.stbl;
        let mut time_list = Vec::with_capacity(track.sample_count() as usize);
        let mut at = 0u64;
        for entry in &stbl.stts.entries {
            for _ in 0..entry.sample_count {
                time_list.push((at, at as i64, stbl.stss.is_none()));
                at += u64::from(entry.sample_delta);
            }
        }
        if let Some(ctts) = &stbl.ctts {
            let mut index = 0;
            for entry in &ctts.entries {
                for _ in 0..entry.sample_count {
                    if let Some(time) = time_list.get_mut(index) {
                        time.1 = time.0 as i64 + i64::from(entry.sample_offset);
                    }
                    index += 1;
                }
            }
        }
        if let Some(stss) = &stbl.stss {
            for &id in &stss.entries {
                if let Some(time) = time_list.get_mut((id as usize).saturating_sub(1)) {
                    time.2 = true;
                }
            }
        }
        let first = time_list.iter().map(|time| time.1).min().unwrap_or(0);
        TrackTime { id: track.track_id(), timescale: track.timescale().max(1), time_list, first }
    }

    /// a time of the track in ms from where it begins, rounded up (a video seeking there shows that frame)
    fn ms_of(&self, time: i64) -> u64 {
        let from = (time - self.first).max(0) as u128;
        ((from * 1000).div_ceil(u128::from(self.timescale))) as u64
    }

    /// where a frame is shown, in ms
    fn shown_ms(&self, index: usize) -> u64 {
        self.time_list.get(index).map_or_else(|| self.end_ms(), |time| self.ms_of(time.1))
    }

    /// where the track ends: the last frame shown and its length
    fn end_ms(&self) -> u64 {
        let last = self.time_list.iter().map(|time| time.1).max().unwrap_or(0);
        let length = self.time_list.windows(2).last().map_or(0, |pair| pair[1].0 - pair[0].0) as i64;
        self.ms_of(last + length)
    }

    /// the key frames, in ms: where a cut without encoding may begin
    fn border_list(&self) -> Vec<u64> {
        let mut list: Vec<u64> = self.time_list.iter().filter(|time| time.2).map(|time| self.ms_of(time.1)).collect();
        list.sort_unstable();
        list.dedup();
        list
    }
}

/// an mp4 read for a cut: its video (H.264) and its sound, if any
struct Mp4Source {
    reader: mp4::Mp4Reader<BufReader<File>>,
    video: usize,
    sound: Option<usize>,
    track_list: Vec<TrackTime>,
}

impl Mp4Source {
    fn open(path: &Path) -> Result<Mp4Source> {
        let file = File::open(path).map_err(|error| external(format!("{} could not be read: {error}", path.display())))?;
        let size = file.metadata()?.len();
        let reader = mp4::Mp4Reader::read_header(BufReader::new(file), size).map_err(mp4_fail)?;
        let mut id_list: Vec<u32> = reader.tracks().keys().copied().collect();
        id_list.sort_unstable();
        let mut track_list = Vec::new();
        let (mut video, mut sound) = (None, None);
        for id in id_list {
            let track = &reader.tracks()[&id];
            match track.track_type() {
                Ok(mp4::TrackType::Video) if video.is_none() => video = Some(track_list.len()),
                Ok(mp4::TrackType::Audio) if sound.is_none() => sound = Some(track_list.len()),
                _ => continue,
            }
            track_list.push(TrackTime::of(track));
        }
        let video = video.ok_or_else(|| invalid("the mp4 holds no video"))?;
        Ok(Mp4Source { reader, video, sound, track_list })
    }

    fn video(&self) -> &TrackTime {
        &self.track_list[self.video]
    }

    fn track(&self, index: usize) -> &mp4::Mp4Track {
        &self.reader.tracks()[&self.track_list[index].id]
    }

    /// whether its frames can be copied as they are: Err says why not
    fn lossless_check(&self) -> std::result::Result<(), String> {
        let video = self.track(self.video);
        match video.trak.mdia.minf.stbl.stsd.avc1.as_ref() {
            None => return Err(format!("its video is {}, not H.264: it is cut only by encoding it again", video.media_type().map_or_else(|_| "of another kind".to_string(), |kind| kind.to_string()))),
            Some(avc1) if avc1.avcc.length_size_minus_one & 3 != 3 => return Err("its video tells the length of its parts otherwise than this cut writes them".to_string()),
            Some(avc1) if avc1.avcc.sequence_parameter_sets.len() != 1 || avc1.avcc.picture_parameter_sets.len() != 1 => return Err("its video has more than one set of parameters".to_string()),
            Some(_) => {}
        }
        if let Some(sound) = self.sound {
            if self.track(sound).trak.mdia.minf.stbl.stsd.mp4a.is_none() {
                return Err("its sound is not AAC: it is cut only by encoding it again, without the sound".to_string());
            }
        }
        Ok(())
    }

    /// `[start_ms, end_ms)` written to `output`, from the key frame at or before the start to the key frame
    /// at or after the end: `(time kept in ms, frames)`
    fn cut(mut self, output: &Path, start_ms: u64, end_ms: u64, is_sound_kept: bool) -> Result<(u64, u64)> {
        self.lossless_check().map_err(invalid)?;
        let video = self.video();
        let first = video.time_list.iter().enumerate().filter(|(_, time)| time.2 && video.ms_of(time.1) <= start_ms).map(|(index, _)| index).last().unwrap_or(0);
        let end = video.time_list.iter().enumerate().skip(first + 1).find(|(_, time)| time.2 && video.ms_of(time.1) >= end_ms).map_or(video.time_list.len(), |(index, _)| index);
        let (from_ms, to_ms) = (video.shown_ms(first), video.shown_ms(end));
        // what each track keeps: (its index, the first and past the last of its frames)
        let mut plan = vec![(self.video, first, end)];
        if let (Some(sound), true) = (self.sound, is_sound_kept) {
            let track = &self.track_list[sound];
            let kept: Vec<usize> = (0..track.time_list.len()).filter(|index| (from_ms..to_ms).contains(&track.shown_ms(*index))).collect();
            if let (Some(&a), Some(&b)) = (kept.first(), kept.last()) {
                plan.push((sound, a, b + 1));
            }
        }
        let file = File::create(output).map_err(|error| external(format!("{} could not be written: {error}", output.display())))?;
        let config = mp4::Mp4Config {
            major_brand: mp4::FourCC::from(*b"isom"),
            minor_version: 512,
            compatible_brands: [b"isom", b"iso2", b"avc1", b"mp41"].into_iter().map(|brand| mp4::FourCC::from(*brand)).collect(),
            timescale: 1000,
        };
        let mut writer = mp4::Mp4Writer::write_start(BufWriter::new(file), &config).map_err(mp4_fail)?;
        for &(index, _, _) in &plan {
            let track = self.track(index);
            let media_conf = if index == self.video {
                mp4::MediaConfig::AvcConfig(mp4::AvcConfig {
                    width: track.width(),
                    height: track.height(),
                    seq_param_set: track.sequence_parameter_set().map_err(mp4_fail)?.to_vec(),
                    pic_param_set: track.picture_parameter_set().map_err(mp4_fail)?.to_vec(),
                })
            } else {
                mp4::MediaConfig::AacConfig(mp4::AacConfig {
                    bitrate: track.bitrate(),
                    profile: track.audio_profile().map_err(mp4_fail)?,
                    freq_index: track.sample_freq_index().map_err(mp4_fail)?,
                    chan_conf: track.channel_config().map_err(mp4_fail)?,
                })
            };
            let track_type = if index == self.video { mp4::TrackType::Video } else { mp4::TrackType::Audio };
            writer.add_track(&mp4::TrackConfig { track_type, timescale: track.timescale(), language: track.language().to_string(), media_conf }).map_err(mp4_fail)?;
        }
        // the frames of the tracks written in the order of their times, so the sound lies beside its picture
        let mut next: Vec<usize> = plan.iter().map(|(_, from, _)| *from).collect();
        loop {
            let pick = (0..plan.len())
                .filter(|&slot| next[slot] < plan[slot].2)
                .min_by_key(|&slot| {
                    let track = &self.track_list[plan[slot].0];
                    track.ms_of(track.time_list[next[slot]].0 as i64)
                });
            let Some(slot) = pick else { break };
            let id = self.track_list[plan[slot].0].id;
            let sample = self.reader.read_sample(id, next[slot] as u32 + 1).map_err(mp4_fail)?.ok_or_else(|| invalid("a frame of the mp4 is missing"))?;
            writer.write_sample(slot as u32 + 1, &sample).map_err(mp4_fail)?;
            next[slot] += 1;
        }
        writer.write_end().map_err(mp4_fail)?;
        drop(writer);
        // a first frame shown after the video begins (frames told from later ones, B-frames): an edit list
        // shows the video from it, as its source did, so the cut begins at 0
        let video = self.video();
        let shown_first = (first..end).map(|index| video.time_list[index].1 - video.time_list[first].0 as i64).min().unwrap_or(0);
        if shown_first > 0 {
            edit_list_add(output, shown_first as u32, to_ms - from_ms)?;
        }
        Ok((to_ms - from_ms, (end - first) as u64))
    }
}

/// An edit list put in the first track of an mp4 (its video) whose moov is the last box of the file: the
/// track shown from `media_time` (its own unit) for `duration_ms` (the movie's unit, ms). The moov is read,
/// a box edts › elst put after the track's tkhd, the sizes of trak and moov grown, and the moov written
/// again in its place (the frames before it do not move)
fn edit_list_add(path: &Path, media_time: u32, duration_ms: u64) -> Result<()> {
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let end = file.metadata()?.len();
    let top = box_list(&mut file, 0, end)?;
    let Some(&(_, moov_from, moov_to)) = top.iter().find(|(kind, _, _)| kind == b"moov") else { return Err(invalid("the mp4 written has no moov")) };
    let moov_at = moov_from - 8;
    if moov_to != end {
        return Err(invalid("the moov of the mp4 written is not its last box"));
    }
    let Some(&(_, trak_from, trak_to)) = box_list(&mut file, moov_from, moov_to)?.iter().find(|(kind, _, _)| kind == b"trak") else { return Err(invalid("the mp4 written has no track")) };
    let Some(&(_, _, tkhd_to)) = box_list(&mut file, trak_from, trak_to)?.iter().find(|(kind, _, _)| kind == b"tkhd") else { return Err(invalid("the track written has no tkhd")) };
    let mut moov = vec![0u8; (moov_to - moov_at) as usize];
    file.seek(SeekFrom::Start(moov_at))?;
    file.read_exact(&mut moov)?;
    let mut elst = Vec::with_capacity(36);
    elst.extend_from_slice(&36u32.to_be_bytes());
    elst.extend_from_slice(b"edts");
    elst.extend_from_slice(&28u32.to_be_bytes());
    elst.extend_from_slice(b"elst");
    elst.extend_from_slice(&[0, 0, 0, 0]);
    elst.extend_from_slice(&1u32.to_be_bytes());
    elst.extend_from_slice(&(duration_ms.min(u64::from(u32::MAX)) as u32).to_be_bytes());
    elst.extend_from_slice(&media_time.to_be_bytes());
    elst.extend_from_slice(&1u16.to_be_bytes());
    elst.extend_from_slice(&0u16.to_be_bytes());
    let grow = |bytes: &mut Vec<u8>, at: usize| {
        let size = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) + elst.len() as u32;
        bytes[at..at + 4].copy_from_slice(&size.to_be_bytes());
    };
    grow(&mut moov, 0);
    grow(&mut moov, (trak_from - 8 - moov_at) as usize);
    let insert_at = (tkhd_to - moov_at) as usize;
    moov.splice(insert_at..insert_at, elst.iter().copied());
    file.set_len(moov_at)?;
    file.seek(SeekFrom::Start(moov_at))?;
    std::io::Write::write_all(&mut file, &moov)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::Rect;
    use crate::record::{RecordFormat, RecordOption, Recorder};

    const PRECISE: CutOption = CutOption { is_lossless: false, is_sound_removed: false, key_frame_seconds: 1.0 };
    const LOSSLESS: CutOption = CutOption { is_lossless: true, is_sound_removed: false, key_frame_seconds: 1.0 };

    #[test]
    fn a_gif_is_cut_to_its_range() {
        let dir = std::env::temp_dir().join(format!("scap-trim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("whole.gif");
        let recorder = Recorder::start(RecordOption { rect: Rect::new(0, 760, 120, 60), fps: 20, with_pointer: false, format: RecordFormat::Gif, path: path.clone(), bitrate_mbps: 0.0, key_frame_seconds: 0.0 }).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(900));
        recorder.stop().unwrap();
        let info = video_info(&path).unwrap();
        let whole = info["durationMs"].as_u64().unwrap();
        assert!(whole >= 600, "{info}");
        assert_eq!(info["hasSound"], json!(false));
        let cut = dir.join("cut.gif");
        let done = video_trim(&path, &cut, 200, 500, PRECISE).unwrap();
        let kept = done["timeMs"].as_u64().unwrap();
        assert!((280..=320).contains(&kept), "{done}");
        assert_eq!(video_info(&cut).unwrap()["durationMs"].as_u64().unwrap(), kept);
        assert!(done["frameCount"].as_u64().unwrap() >= 3 && done["frameCount"].as_u64().unwrap() < info_frames(&path));
        assert!(video_trim(&path, &dir.join("none.gif"), 500, 200, PRECISE).is_err());
        assert!(video_trim(&path, &dir.join("none.gif"), whole + 1000, whole + 2000, PRECISE).is_err());
        // every frame of a gif is a border: a lossless cut keeps whole frames
        let border_list: Vec<u64> = info["borderList"].as_array().unwrap().iter().map(|ms| ms.as_u64().unwrap()).collect();
        assert_eq!(border_list.len() as u64, info["frameCount"].as_u64().unwrap());
        let whole_frames = video_trim(&path, &dir.join("frames.gif"), 230, 470, LOSSLESS).unwrap();
        assert!(border_list.contains(&whole_frames["startMs"].as_u64().unwrap()) && whole_frames["startMs"].as_u64().unwrap() <= 230, "{whole_frames}");
        assert!(whole_frames["endMs"].as_u64().unwrap() >= 470, "{whole_frames}");
        assert_eq!(whole_frames["timeMs"].as_u64().unwrap(), whole_frames["endMs"].as_u64().unwrap() - whole_frames["startMs"].as_u64().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Windows alone (Media Foundation): run where the screens may be a stand-in (SCAP_CAPTURE_STAND_IN=1)
    #[cfg(windows)]
    #[test]
    fn an_mp4_is_cut_to_its_range() {
        let dir = std::env::temp_dir().join(format!("scap-trim-mp4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("whole.mp4");
        let recorder = Recorder::start(RecordOption { rect: Rect::new(0, 0, 320, 240), fps: 20, with_pointer: false, format: RecordFormat::Mp4, path: path.clone(), bitrate_mbps: 0.0, key_frame_seconds: 0.0 }).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2000));
        recorder.stop().unwrap();
        let info = video_info(&path).unwrap();
        assert!(info["durationMs"].as_u64().unwrap() >= 1500, "{info}");
        assert_eq!(info["hasSound"], json!(false));
        let cut = dir.join("cut.mp4");
        let done = video_trim(&path, &cut, 500, 1300, PRECISE).unwrap();
        let kept = video_info(&cut).unwrap()["durationMs"].as_u64().unwrap();
        assert!((600..=1000).contains(&kept), "{done} {kept}");
        assert!(done["frameCount"].as_u64().unwrap() >= 10, "{done}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// an mp4 of H.264 with sound (tests/fixture: 4 s, 20 frames a second, a key frame every half second,
    /// frames told from the frames after them too): cut without encoding, at its borders
    #[test]
    fn an_mp4_is_cut_at_its_key_frames_without_encoding() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixture/key-frame-every-half-second.mp4");
        let info = video_info(&path).unwrap();
        assert_eq!(info["borderList"], json!([0, 500, 1000, 1500, 2000, 2500, 3000, 3500]), "{info}");
        assert_eq!(info["frameCount"], json!(80));
        assert_eq!(info["hasSound"], json!(true));
        assert!(info.get("losslessWhyNot").is_none(), "{info}");
        let dir = std::env::temp_dir().join(format!("scap-cut-mp4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // inside the borders: widened to them
        let cut = dir.join("cut.mp4");
        let done = video_trim(&path, &cut, 1200, 2300, LOSSLESS).unwrap();
        assert_eq!((done["startMs"].as_u64(), done["endMs"].as_u64(), done["timeMs"].as_u64(), done["frameCount"].as_u64()), (Some(1000), Some(2500), Some(1500), Some(30)), "{done}");
        let read = video_info(&cut).unwrap();
        assert_eq!(read["borderList"], json!([0, 500, 1000]), "{read}");
        assert_eq!(read["frameCount"], json!(30));
        assert_eq!(read["hasSound"], json!(true));
        assert!((1450..=1550).contains(&read["durationMs"].as_u64().unwrap()), "{read}");
        // to the end, the sound left out
        let quiet = dir.join("quiet.mp4");
        let done = video_trim(&path, &quiet, 3000, 4000, CutOption { is_lossless: true, is_sound_removed: true, key_frame_seconds: 1.0 }).unwrap();
        assert_eq!((done["startMs"].as_u64(), done["frameCount"].as_u64()), (Some(3000), Some(20)), "{done}");
        assert_eq!(video_info(&quiet).unwrap()["hasSound"], json!(false));
        if let Some(ffmpeg) = ["/opt/homebrew/opt/ffmpeg-full/bin/ffmpeg", "/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"].into_iter().find(|path| Path::new(path).is_file()) {
            // where ffmpeg is, it decodes every frame of both without a word of error
            for file in [&cut, &quiet] {
                let out = std::process::Command::new(ffmpeg).args(["-v", "error", "-i"]).arg(file).args(["-f", "null", "-"]).output().unwrap();
                assert!(out.status.success() && out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
                // its first frame shown at 0: the edit list of a video whose frames are told from later ones
                let probe = std::process::Command::new(Path::new(ffmpeg).with_file_name("ffprobe")).args(["-v", "error", "-select_streams", "v", "-show_entries", "stream=start_time", "-of", "csv=p=0"]).arg(file).output().unwrap();
                assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "0.000000");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn info_frames(path: &Path) -> u64 {
        gif_frame_list(path).unwrap().len() as u64
    }
}
