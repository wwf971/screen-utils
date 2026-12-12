// A recording shown in its tab (doc/scap_impl_ui.md#a-recording): the video itself, played where it
// stands, with where its file is. A recording is its file (it was written as it was recorded): the
// tab changes nothing of it. Its file deleted or gone, the tab says where it was. A right click opens
// the menu of the tab (onMenu).
//
// Edit (View › Edit the video, the toolbar): a mode, as Draw is for a picture. A panel under the video
// (VideoEditPanel) holds a timeline (the kit's TimelineBar): the range kept between two handles, the
// video shown at a handle while it is dragged, a pointer where the video stands (dragged, or pressed
// anywhere on the bar), the key frames marked along it, zoomed by Ctrl + the wheel for a long video.
// Lossless (the default): the cut is made at key frames without encoding again, so the handles snap
// to them; off, it is cut to the frame and encoded again. Save writes the range over the file, Save as
// new file… beside it. What the edit keeps is kept with the recording as it changes (videoEditKeep):
// it is there again when the tab or the app is opened again, until it is applied or the recording is
// let go of. A gif is shown a frame at a time while it is edited (the kit's AnimatedImage), driven by
// the same code as a video.
import { useEffect, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Button from '@mui/material/Button';
import Checkbox from '@mui/material/Checkbox';
import IconButton from '@mui/material/IconButton';
import Switch from '@mui/material/Switch';
import Typography from '@mui/material/Typography';
import FolderOpenOutlined from '@mui/icons-material/FolderOpenOutlined';
import PauseOutlined from '@mui/icons-material/PauseOutlined';
import PlayArrowOutlined from '@mui/icons-material/PlayArrowOutlined';
import SkipNextOutlined from '@mui/icons-material/SkipNextOutlined';
import SkipPreviousOutlined from '@mui/icons-material/SkipPreviousOutlined';
import { ActionButton, sizeText, WhyDisabled } from '@wwf971/react-comp-misc/mui';
import { AnimatedImage } from '@wwf971/react-comp-misc/mui/AnimatedImage.jsx';
import { clockText, TimelineBar } from '@wwf971/react-comp-misc/mui/TimelineBar.jsx';
import { call, fileUrl, pathOpen, pathReveal, savePick } from '../api.js';
import { t } from '../i18n.js';
import { store, videoApply, videoEditKeep } from '../store.js';

// a time of a video as it is read: 01:02.35
export const clockOf = clockText;

// the last border at or before a time, and the first at or after it (else the end of the video)
const borderBefore = (borderList, ms) => borderList.filter((one) => one <= ms).reduce((pick, one) => Math.max(pick, one), 0);
const borderAfter = (borderList, ms, duration) => borderList.filter((one) => one >= ms).reduce((pick, one) => Math.min(pick, one), duration);

const VideoEditPanel = observer(function VideoEditPanel({ capture, media, mediaKey, info }) {
  const record = capture.record ?? {};
  const duration = info?.durationMs || record.timeMs || 0;
  const kept = capture.videoEdit;
  const borderList = info?.borderList ?? [];
  const frameMs = info?.fps ? 1000 / info.fps : 0;
  // half a frame before a time: the last frame shown before it (where the range ends, the last frame kept)
  const halfFrame = frameMs ? frameMs / 2 : 1;
  const whyNoLossless = info?.losslessWhyNot ? t('This video cannot be cut without encoding it again: {why}', { why: info.losslessWhyNot }) : '';
  const [isLossless, isLosslessSet] = useState(kept?.isLossless ?? true);
  const isLosslessOn = isLossless && !whyNoLossless;
  const [isSoundRemoved, isSoundRemovedSet] = useState(Boolean(kept?.isSoundRemoved));
  const [range, rangeSet] = useState(() => [kept?.startMs ?? 0, kept?.endMs ?? duration]);
  const [position, positionSet] = useState(0);
  const [isPlaying, isPlayingSet] = useState(false);
  // where "Play the range" stops
  const playingTo = useRef(null);

  // the video read again (another file, another length): the range the edit keeps, else all of it
  useEffect(() => { if (duration) rangeSet([kept?.startMs ?? 0, Math.min(kept?.endMs ?? duration, duration)]); }, [duration, record.path]);
  // lossless: the range stands at borders, as the cut will be made
  useEffect(() => {
    if (!isLosslessOn || !info?.borderList || !duration) return;
    rangeSet(([from, to]) => {
      const start = borderBefore(borderList, from);
      const end = Math.max(borderAfter(borderList, to, duration), borderAfter(borderList, start + 1, duration));
      return start === from && end === to ? [from, to] : [start, end];
    });
  }, [isLosslessOn, info, duration]);
  const isWhole = range[0] <= 0 && range[1] >= duration;
  const isSoundGone = Boolean(info?.hasSound) && (!isLosslessOn || isSoundRemoved);

  // kept with the recording a moment after it stops changing; nothing kept while it says what is done
  // anyway (the whole video, lossless, its sound)
  const isFirst = useRef(true);
  useEffect(() => {
    if (isFirst.current) { isFirst.current = false; return undefined; }
    const isDefault = isWhole && isLossless && !isSoundRemoved;
    const edit = isDefault ? null : { startMs: Math.round(range[0]), endMs: Math.round(range[1]), isLossless, isSoundRemoved };
    const timer = setTimeout(() => videoEditKeep(capture.id, edit), 400);
    return () => clearTimeout(timer);
  }, [range[0], range[1], isLossless, isSoundRemoved]);

  // where the video stands, followed while it plays (each frame) and when it is sought
  useEffect(() => {
    const element = media.current;
    if (!element) return undefined;
    let frame = 0;
    const follow = () => {
      const ms = element.currentTime * 1000;
      positionSet(ms);
      if (playingTo.current !== null && ms >= playingTo.current) {
        element.pause();
        playingTo.current = null;
      }
    };
    const loop = () => { follow(); if (!element.paused) frame = requestAnimationFrame(loop); };
    const onPlay = () => { isPlayingSet(true); cancelAnimationFrame(frame); frame = requestAnimationFrame(loop); };
    const onPause = () => { isPlayingSet(false); cancelAnimationFrame(frame); follow(); };
    const nameList = [['play', onPlay], ['pause', onPause], ['seeked', follow], ['timeupdate', follow], ['loadedmetadata', follow]];
    nameList.forEach(([name, listener]) => element.addEventListener(name, listener));
    isPlayingSet(!element.paused);
    follow();
    return () => { cancelAnimationFrame(frame); nameList.forEach(([name, listener]) => element.removeEventListener(name, listener)); };
  }, [mediaKey]);

  const seek = (ms) => {
    const element = media.current;
    const at = Math.min(Math.max(ms, 0), duration || ms);
    if (element) element.currentTime = at / 1000;
    positionSet(at);
  };
  const play = () => { playingTo.current = null; media.current?.play()?.catch?.(() => {}); };
  const pause = () => { playingTo.current = null; media.current?.pause(); };
  const playRange = () => {
    seek(range[0]);
    playingTo.current = range[1];
    media.current?.play()?.catch?.(() => {});
  };
  // a handle dragged: the video shows where it stands (the end: the last frame kept)
  const onRangeChange = (next, { which }) => {
    if (isPlaying) pause();
    rangeSet(next);
    seek(which === 'from' ? next[0] : Math.max(next[0], next[1] - halfFrame));
  };
  const least = Math.max(frameMs, 10);
  const beginHere = () => {
    const from = isLosslessOn ? borderBefore(borderList, position + 0.5) : Math.round(position);
    if (from < range[1]) rangeSet([from, range[1]]);
  };
  const endHere = () => {
    // a gif keeps the frame shown at the pointer; an mp4 ends at the key frame at or after it
    const to = isLosslessOn ? borderAfter(borderList, Math.max(position + (isGif ? 0.5 : 0), range[0] + 1), duration) : Math.round(position);
    if (to > range[0]) rangeSet([range[0], Math.max(to, range[0] + least)]);
  };
  const whyNoBegin = position >= range[1] ? t('The pointer stands after the end of the range.') : '';
  const whyNoEnd = position <= range[0] ? t('The pointer stands before the start of the range.') : '';
  const whyNothing = !duration ? t('The video is being read…') : isWhole && !isSoundGone ? t('Nothing is cut: the whole video is kept.') : '';
  const saveAsNew = async () => {
    const dir = String(record.path ?? '').replace(/[\\/][^\\/]*$/, '');
    const separator = String(record.path ?? '').includes('\\') ? '\\' : '/';
    const path = await savePick({ title: t('Save as new file'), defaultPath: `${dir}${separator}${capture.name}_cut.${record.format}`, filterList: [{ name: record.format === 'gif' ? 'GIF' : 'MP4', extensions: [record.format] }] });
    if (path) await videoApply(capture.id, 'new', path);
  };
  const whySound = !info?.hasSound ? t('This video has no sound: a recording is made without it.') : !isLosslessOn ? t('Encoded again, a cut keeps the frames alone: the sound always goes.') : '';
  // a gif is whole frames, each a border: its words say frames, not key frames
  const isGif = record.format === 'gif';
  const beginTitle = !isLosslessOn ? t('The range begins where the pointer stands.') : isGif ? t('The range begins at the frame shown at the pointer.') : t('The range begins at the key frame at or before the pointer.');
  const endTitle = !isLosslessOn ? t('The range ends where the pointer stands.') : isGif ? t('The range ends after the frame shown at the pointer.') : t('The range ends at the key frame at or after the pointer.');
  const losslessTitle = isGif
    ? t('A gif is whole frames: kept whole, as they are, the handles snap to them. Off: the range is cut to the ms, the frames at its ends shown shorter.')
    : t('Nothing is encoded again: quick, and the picture stays as it is. A cut can begin and end only at a key frame (the marks on the bar), so the handles snap to them. Off: cut to the frame and encoded again, slower.');
  const losslessSaid = isGif
    ? (isLosslessOn ? t('whole frames, as they are') : t('to the ms, the frames at the ends shortened'))
    : (isLosslessOn ? t('cut at key frames, not encoded again') : t('cut to the frame, encoded again'));
  const transport = (label, Icon, onClick) => <IconButton size="small" aria-label={label} title={label} onClick={onClick}><Icon fontSize="small" /></IconButton>;
  const losslessBox = (
    <Checkbox size="small" checked={isLosslessOn} disabled={Boolean(whyNoLossless)} onChange={(event) => isLosslessSet(event.target.checked)}
      slotProps={{ input: { 'aria-label': t('Lossless') } }} sx={{ p: 0.5 }} />
  );
  return (
    <Box role="region" aria-label={t('Edit the video')} sx={{ flex: 'none', display: 'flex', flexDirection: 'column', gap: 0.75, px: 2, pt: 1, pb: 1.25, bgcolor: 'background.paper', borderTop: 1, borderColor: 'divider' }}>
      <TimelineBar duration={duration} range={range} onRangeChange={onRangeChange} position={position} onPositionChange={(ms) => { if (isPlaying) pause(); seek(ms); }}
        markList={borderList} isSnapping={isLosslessOn} markLabel={isGif ? t('Frame') : t('Key frame')} minLength={least} stepMs={frameMs} label={t('The range kept')} />
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
        <Box sx={{ display: 'flex', alignItems: 'center' }}>
          {transport(t('To the start of the range'), SkipPreviousOutlined, () => seek(range[0]))}
          {isPlaying ? transport(t('Pause'), PauseOutlined, pause) : transport(t('Play'), PlayArrowOutlined, play)}
          {transport(t('To the end of the range'), SkipNextOutlined, () => seek(Math.max(range[0], range[1] - halfFrame)))}
        </Box>
        <Typography variant="body2" sx={{ fontVariantNumeric: 'tabular-nums', minWidth: 120 }}>{`${clockOf(position)} / ${clockOf(duration)}`}</Typography>
        <ActionButton variant="outlined" disabled={Boolean(whyNoBegin)} disabledWhy={whyNoBegin} title={beginTitle} onClick={beginHere}>{t('Begin here')}</ActionButton>
        <ActionButton variant="outlined" disabled={Boolean(whyNoEnd)} disabledWhy={whyNoEnd} title={endTitle} onClick={endHere}>{t('End here')}</ActionButton>
        <ActionButton variant="outlined" onClick={playRange} title={t('Plays from the start of the range and stops at its end.')}>{t('Play the range')}</ActionButton>
        <ActionButton variant="text" disabled={isWhole} disabledWhy={t('The whole video is kept already.')} onClick={() => rangeSet([0, duration])}>{t('The whole video')}</ActionButton>
      </Box>
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
        <Box component="label" sx={{ display: 'flex', alignItems: 'center', cursor: whyNoLossless ? 'default' : 'pointer' }} title={whyNoLossless ? undefined : losslessTitle}>
          {whyNoLossless ? <WhyDisabled why={whyNoLossless}>{losslessBox}</WhyDisabled> : losslessBox}
          <Typography variant="body2">{t('Lossless')}</Typography>
          <Typography variant="body2" color="text.secondary" sx={{ ml: 0.75 }}>{losslessSaid}</Typography>
        </Box>
        <Box component="label" sx={{ display: 'flex', alignItems: 'center', gap: 0.5, ml: 1, cursor: whySound ? 'default' : 'pointer' }}>
          {whySound
            ? <WhyDisabled why={whySound}><Switch size="small" checked={isSoundGone} disabled /></WhyDisabled>
            : <Switch size="small" checked={isSoundRemoved} onChange={(event) => isSoundRemovedSet(event.target.checked)} slotProps={{ input: { 'aria-label': t('Remove the sound') } }} />}
          <Typography variant="body2" color={whySound ? 'text.secondary' : 'text.primary'}>{t('Remove the sound')}</Typography>
        </Box>
        <Box sx={{ flex: 1 }} />
        <Typography variant="body2" sx={{ flex: 'none', fontVariantNumeric: 'tabular-nums' }}>
          {t('Keep {from} – {to} ({length} of {whole})', { from: clockOf(range[0]), to: clockOf(range[1]), length: clockOf(range[1] - range[0]), whole: clockOf(duration) })}
        </Typography>
        <ActionButton variant="outlined" busyKey="video" disabled={Boolean(whyNothing)} disabledWhy={whyNothing} onClick={saveAsNew}>{t('Save as new file…')}</ActionButton>
        <ActionButton variant="contained" busyKey="video" disabled={Boolean(whyNothing)} disabledWhy={whyNothing}
          title={t('Writes the range over the file; the file as it was goes to the Recycle Bin.')} onClick={() => videoApply(capture.id, 'replace')}>{t('Save')}</ActionButton>
      </Box>
      {info?.error ? <Typography variant="body2" color="error">{info.error}</Typography> : null}
    </Box>
  );
});

export const RecordView = observer(function RecordView({ capture, onMenu }) {
  const record = capture.record ?? {};
  const media = useRef(null);
  // the file read again once it changed (an edit applied): another address for the same place
  const url = `${fileUrl(`record/${capture.id}`)}#${record.size ?? ''}-${record.timeMs ?? ''}`;
  const seconds = Math.round((record.timeMs ?? 0) / 100) / 10;
  const isFound = capture.isFileFound !== false;
  const isEdit = store.isVideoEditShown && isFound;
  const isGif = record.format === 'gif';
  // what the edit needs of the video: its length, frames, key frames, sound (capture/video/info)
  const [info, infoSet] = useState(null);
  useEffect(() => {
    if (!isEdit) return undefined;
    let isLive = true;
    call('capture/video/info', { id: capture.id }).then((got) => { if (isLive) infoSet(got); }).catch((error) => { if (isLive) infoSet({ error: error.message }); });
    return () => { isLive = false; };
  }, [isEdit, capture.id, record.path, record.size]);
  // in the edit, a press on the picture plays or stops it (the timeline under it stands for the controls)
  const toggle = () => { const element = media.current; if (!element) return; if (element.paused) element.play()?.catch?.(() => {}); else element.pause(); };
  const shownStyle = { maxWidth: '100%', maxHeight: '100%', boxShadow: '0 2px 10px rgba(0,0,0,0.25)' };
  return (
    <Box onContextMenu={(event) => { event.preventDefault(); onMenu?.({ x: event.clientX, y: event.clientY }); }}
      sx={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', bgcolor: '#c8c8c8', '@media (prefers-color-scheme: dark)': { bgcolor: '#262626' } }}>
      <Box sx={{ flex: 1, minHeight: 0, display: 'flex', alignItems: 'center', justifyContent: 'center', p: 2 }}>
        {!isFound
          ? (
            <Typography sx={{ fontSize: 15, textAlign: 'center', color: '#333', '@media (prefers-color-scheme: dark)': { color: '#ccc' } }}>
              {capture.deleted ? t('File deleted: {path}', { path: capture.deleted.path }) : t('Its file is no longer there: {path}', { path: record.path })}
            </Typography>
          )
          : isGif && isEdit
          ? <AnimatedImage key={url} ref={media} src={url} alt={capture.name} frameStartList={info?.borderList} onClick={toggle} style={{ ...shownStyle, objectFit: 'contain' }} />
          : isGif
          ? <img src={url} alt={capture.name} style={shownStyle} />
          : <video key={url} ref={media} src={url} controls={!isEdit} onClick={isEdit ? toggle : undefined} style={{ ...shownStyle, background: '#000' }} />}
      </Box>
      {isEdit ? <VideoEditPanel capture={capture} media={media} mediaKey={`${url}|${isGif}`} info={info} /> : null}
      <Box sx={{ flex: 'none', display: 'flex', alignItems: 'center', gap: 1.5, px: 1.5, py: 1, bgcolor: 'background.paper', borderTop: 1, borderColor: 'divider', minWidth: 0 }}>
        <Typography variant="body2" sx={{ flex: 1, minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', fontVariantNumeric: 'tabular-nums' }} title={record.path}>{record.path}</Typography>
        <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none', fontVariantNumeric: 'tabular-nums' }}>
          {`${seconds} s · ${record.frameCount ?? 0} ${t('frames')} · ${sizeText(record.size ?? 0)}`}
        </Typography>
        <WhyDisabled why={isFound ? '' : t('Its file is no longer there.')}>
          <Button startIcon={<PlayArrowOutlined />} disabled={!isFound} onClick={() => pathOpen(record.path)} sx={{ flex: 'none' }}>{t('Open')}</Button>
        </WhyDisabled>
        <WhyDisabled why={isFound ? '' : t('Its file is no longer there.')}>
          <Button startIcon={<FolderOpenOutlined />} disabled={!isFound} onClick={() => pathReveal(record.path)} sx={{ flex: 'none' }}>{t('Show in folder')}</Button>
        </WhyDisabled>
      </Box>
    </Box>
  );
});
