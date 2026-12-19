// The compress mode (doc/scap_impl_ui.md#compressed; View › Compress, Compress of the toolbar): the
// picture of the tab shown made smaller in several ways, looked at closely before one is saved.
//
//   the bar     the way (JPEG, WebP, PNG of fewer colors), the scale of the pixels, the level typed;
//               the original's size (its file's, else as a PNG of all its colors)
//   the strip   a candidate a level of the way: its size and how much of the original it is
//   the view    the candidate chosen, as large as the original stands at the zoom of the tab (Ctrl +
//               the wheel, the zoom of the toolbar), dragged around; Space held, or Original held,
//               shows the original at the same place; ← → the level before and after
//   the foot    what is chosen; Save in place, Save as a new image (a tab of its own), Close
//
// The candidates are made one at a time, the one chosen first (compress-make.js), each kept while the
// mode stays on the same picture.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import ButtonBase from '@mui/material/ButtonBase';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Tooltip from '@mui/material/Tooltip';
import Typography from '@mui/material/Typography';
import CloseOutlined from '@mui/icons-material/CloseOutlined';
import ImageOutlined from '@mui/icons-material/ImageOutlined';
import SaveAsOutlined from '@mui/icons-material/SaveAsOutlined';
import SaveOutlined from '@mui/icons-material/SaveOutlined';
import { ActionButton, sizeText } from '@wwf971/react-comp-misc/mui';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { SIDEWAYS_SCROLL_SX } from '@wwf971/react-comp-misc/mui/SidewaysScroll.jsx';
import { candidateKeyOf, LEVEL_RANGE_BY_METHOD, levelListOf, levelNormal, LEVEL_FIRST_BY_METHOD, METHOD_LIST, percentOf, SCALE_LIST } from '../compress.js';
import { compressMakerOf } from '../compress-make.js';
import { t } from '../i18n.js';
import { compressApply, compressToggle, picture, store, zoomOf, zoomStep } from '../store.js';

const METHOD_WORD = { jpg: 'JPEG', webp: 'WebP', png: 'PNG, fewer colors' };
const METHOD_SAID = {
  jpg: 'Quality 1 to 100. Small files for photographs; at a low quality the edges of letters get fuzzy.',
  webp: 'Quality 1 to 100, often smaller than JPEG at the same look. Some older programs do not open .webp.',
  png: 'Fewer colors, nothing else lost: often the smallest for screenshots of text and windows, which stay sharp; gradients and photographs band.',
};
const BASE_KEY = candidateKeyOf({ method: 'png', level: 0, scale: 1 });

// what a level of a way is called
const levelWordOf = (method, level) => (method === 'png' ? (level ? t('{count} colors', { count: level }) : t('All colors')) : t('Quality {level}', { level }));

// a candidate of the strip: its level, its size, how much of the original it is
function CandidateTile({ method, level, result, original, isChosen, onChoose }) {
  return (
    <ButtonBase onClick={onChoose} aria-pressed={isChosen}
      sx={{ flex: 'none', width: 140, display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: 0.25, px: 1, py: 0.75, borderRadius: 1.5, textAlign: 'left',
        border: 1.5, borderColor: isChosen ? 'primary.main' : 'divider', bgcolor: isChosen ? 'action.selected' : 'background.paper', '&:hover': { borderColor: isChosen ? 'primary.main' : 'text.secondary' } }}>
      <Typography component="span" sx={{ fontSize: 13, fontWeight: 600 }}>{levelWordOf(method, level)}</Typography>
      <Typography component="span" sx={{ fontSize: 12.5, fontVariantNumeric: 'tabular-nums', color: result?.problem ? 'error.main' : 'text.primary' }}>
        {result?.problem ? t('Failed') : result ? sizeText(result.size) : '…'}
      </Typography>
      <Typography component="span" noWrap sx={{ fontSize: 12, color: 'text.secondary', fontVariantNumeric: 'tabular-nums', maxWidth: '100%' }}>
        {result && !result.problem ? t('{percent} of the original', { percent: percentOf(result.size, original) || '?' }) : ' '}
      </Typography>
    </ButtonBase>
  );
}

export const CompressView = observer(function CompressView({ capture }) {
  const { method, level, scale } = store.compress;
  const ground = useRef(null);
  const pan = useRef(null);
  const [maker, makerSet] = useState(null);
  const [pictureUrl, pictureUrlSet] = useState('');
  const [resultByKey, resultByKeySet] = useState(() => new Map());
  const [isOriginal, originalSet] = useState(false);
  const [shownUrl, shownUrlSet] = useState('');
  const ratio = window.devicePixelRatio || 1;
  const zoom = zoomOf(capture);
  const shown = { width: (capture.width * zoom) / ratio, height: (capture.height * zoom) / ratio };

  // the picture as it is seen, and the maker of its candidates, again when its image changes
  useEffect(() => {
    let isGone = false;
    let made = null;
    let url = '';
    resultByKeySet(new Map());
    shownUrlSet('');
    picture(capture).then((blob) => {
      if (isGone) return;
      url = URL.createObjectURL(blob);
      pictureUrlSet(url);
      made = compressMakerOf(blob);
      makerSet(made);
    }).catch((error) => store.noticeSet('error', error.message));
    return () => { isGone = true; made?.dispose(); if (url) URL.revokeObjectURL(url); makerSet(null); };
  }, [capture.id, capture.imageVersion]);

  // the one chosen first, the original's PNG when no file says its size, then the strip
  const isFileBase = Boolean(capture.saved?.path && !capture.isDirty && capture.fileSize > 0);
  useEffect(() => {
    if (!maker) return;
    const ask = (candidate, isFirst) => maker.ask(candidate, { isFirst })
      .then((made) => resultByKeySet((now) => new Map(now).set(made.key, made)))
      .catch((error) => resultByKeySet((now) => new Map(now).set(candidateKeyOf(candidate), { problem: error.message })));
    ask({ method, level, scale }, true);
    if (!isFileBase) ask({ method: 'png', level: 0, scale: 1 }, false);
    levelListOf(method, level).forEach((one) => ask({ method, level: one, scale }, false));
  }, [maker, method, level, scale]);

  const chosenKey = candidateKeyOf({ method, level, scale });
  const chosen = resultByKey.get(chosenKey);
  // the candidate shown stays until the next one is made: the view never flashes
  useEffect(() => { if (chosen?.url) shownUrlSet(chosen.url); }, [chosen?.url]);
  const original = isFileBase ? capture.fileSize : resultByKey.get(BASE_KEY)?.size;
  const levelList = levelListOf(method, level);

  const choose = (patch) => { Object.assign(store.compress, patch); };
  const methodSet = (next) => choose({ method: next, level: LEVEL_FIRST_BY_METHOD[next] });

  // the place measured (the zoom that fits), Ctrl + the wheel zooming, as the canvas does
  useLayoutEffect(() => {
    const element = ground.current;
    if (!element) return undefined;
    const measure = () => { store.viewport = { width: element.clientWidth, height: element.clientHeight }; };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    const wheel = (event) => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      zoomStep(event.deltaY < 0 ? 1 : -1);
    };
    element.addEventListener('wheel', wheel, { passive: false });
    return () => { observer.disconnect(); element.removeEventListener('wheel', wheel); };
  }, []);

  // Space held: the original; ← →: the level before and after (never while a field is typed in)
  useEffect(() => {
    const isTyping = () => { const element = document.activeElement; return Boolean(element && (element.tagName === 'INPUT' || element.tagName === 'TEXTAREA' || element.isContentEditable)); };
    const down = (event) => {
      if (isTyping() || store.dialog) return;
      if (event.key === ' ') { event.preventDefault(); originalSet(true); return; }
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        const list = levelListOf(store.compress.method, store.compress.level);
        const at = list.indexOf(store.compress.level) + (event.key === 'ArrowRight' ? 1 : -1);
        if (at >= 0 && at < list.length) { event.preventDefault(); choose({ level: list[at] }); }
      }
    };
    const up = (event) => { if (event.key === ' ') originalSet(false); };
    const blur = () => originalSet(false);
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', blur);
    return () => { window.removeEventListener('keydown', down); window.removeEventListener('keyup', up); window.removeEventListener('blur', blur); };
  }, []);

  const range = LEVEL_RANGE_BY_METHOD[method];
  const readyWhy = chosen?.problem ? chosen.problem : !chosen ? t('It is being made…') : '';
  const fileName = capture.saved?.path ? capture.saved.path.split(/[\\/]/).pop() : '';
  const extNow = fileName.includes('.') ? fileName.split('.').pop().toLowerCase() : '';
  const replaceSaid = !capture.saved?.path ? t('Not saved yet: it is saved into the save folder as {name}.{ext}.', { name: capture.name, ext: method })
    : extNow === method || (extNow === 'jpeg' && method === 'jpg') ? t('Its file {name} is written over with this picture.', { name: fileName })
      : t('{from} becomes {to}; the old file goes to the Recycle Bin.', { from: fileName, to: `${fileName.replace(/\.[^.]*$/, '')}.${method}` });
  const pressOriginal = { onPointerDown: () => originalSet(true), onPointerUp: () => originalSet(false), onPointerLeave: () => originalSet(false) };
  const viewUrl = isOriginal || !shownUrl ? pictureUrl : shownUrl;

  return (
    <Box sx={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }}>
      {/* going on to a second line when the window is too narrow, a word and its field kept together */}
      <Box role="toolbar" aria-label={t('Compress')} sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 2.5, rowGap: 0.5, flex: 'none', minHeight: 40, px: 1, py: 0.5, borderBottom: 1, borderColor: 'divider', bgcolor: 'background.paper', minWidth: 0 }}>
        <ToggleButtonGroup size="small" exclusive value={method} onChange={(event, next) => { if (next) methodSet(next); }} aria-label={t('How it is made smaller')} sx={{ flex: 'none' }}>
          {METHOD_LIST.map((one) => (
            <ToggleButton key={one} value={one} sx={{ px: '10px !important', height: '28px !important', textTransform: 'none', whiteSpace: 'nowrap' }}>
              <Tooltip describeChild title={t(METHOD_SAID[one])} disableInteractive><span>{t(METHOD_WORD[one])}</span></Tooltip>
            </ToggleButton>
          ))}
        </ToggleButtonGroup>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75, flex: 'none' }}>
        <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Scale')}</Typography>
        <ToggleButtonGroup size="small" exclusive value={scale} onChange={(event, next) => { if (next) choose({ scale: next }); }} aria-label={t('Scale')} sx={{ flex: 'none' }}>
          {SCALE_LIST.map((one) => (
            <ToggleButton key={one} value={one} sx={{ px: '8px !important', height: '28px !important', fontVariantNumeric: 'tabular-nums' }}>{`${Math.round(one * 100)}%`}</ToggleButton>
          ))}
        </ToggleButtonGroup>
        </Box>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75, flex: 'none' }}>
        <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{method === 'png' ? t('Colors') : t('Quality')}</Typography>
        {/* all the colors of a PNG are no number: the field stands empty */}
        <NumberField ariaLabel={method === 'png' ? t('Colors') : t('Quality')} value={level || ''} isEmptyAllowed={method === 'png'} placeholder={t('All')} min={range.min} max={range.max} step={1}
          onChange={(value) => { choose({ level: value === '' ? (method === 'png' ? 0 : level) : levelNormal(method, value) }); }} sx={{ width: 96, flex: 'none' }} />
        </Box>
        <Box sx={{ flex: 1 }} />
        <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none', fontVariantNumeric: 'tabular-nums' }}>
          {original ? (isFileBase ? t('Original: {size} (its file)', { size: sizeText(original) }) : t('Original: {size} (as a PNG)', { size: sizeText(original) })) : t('Original: …')}
          {` · ${capture.width} x ${capture.height}`}
        </Typography>
      </Box>
      <Box role="listbox" aria-label={t('Candidates')} sx={{ flex: 'none', display: 'flex', gap: 0.75, p: 1, borderBottom: 1, borderColor: 'divider', bgcolor: 'background.default', ...SIDEWAYS_SCROLL_SX }}>
        {levelList.map((one) => {
          const key = candidateKeyOf({ method, level: one, scale });
          return <CandidateTile key={key} method={method} level={one} result={resultByKey.get(key)} original={original} isChosen={key === chosenKey} onChoose={() => choose({ level: one })} />;
        })}
      </Box>
      <Box sx={{ position: 'relative', flex: 1, minHeight: 0, display: 'flex' }}>
        <Box ref={ground} data-compress-view=""
          onPointerDown={(event) => { if (event.button !== 0) return; event.currentTarget.setPointerCapture(event.pointerId); pan.current = { x: event.clientX, y: event.clientY, left: ground.current.scrollLeft, top: ground.current.scrollTop }; }}
          onPointerMove={(event) => { const now = pan.current; if (!now) return; ground.current.scrollLeft = now.left - (event.clientX - now.x); ground.current.scrollTop = now.top - (event.clientY - now.y); }}
          onPointerUp={() => { pan.current = null; }} onPointerCancel={() => { pan.current = null; }}
          sx={{ flex: 1, minHeight: 0, minWidth: 0, overflow: 'auto', display: 'flex', cursor: 'grab', '&:active': { cursor: 'grabbing' }, bgcolor: (theme) => (theme.palette.mode === 'dark' ? '#2a2a2a' : '#c8c8c8'), '@media (prefers-color-scheme: dark)': { bgcolor: '#262626' } }}>
          <Box sx={{ position: 'relative', flex: 'none', m: 'auto', width: shown.width, height: shown.height, boxShadow: '0 0 0 1px rgba(0,0,0,0.25), 0 2px 10px rgba(0,0,0,0.25)', lineHeight: 0, bgcolor: '#ffffff' }}>
            {viewUrl ? <img src={viewUrl} alt={capture.name} draggable={false} style={{ display: 'block', width: '100%', height: '100%', imageRendering: zoom >= 2 ? 'pixelated' : 'auto', userSelect: 'none', pointerEvents: 'none' }} /> : null}
          </Box>
        </Box>
        {/* what is seen, over the view where it stays */}
        <Box aria-live="polite" sx={{ position: 'absolute', left: 10, top: 10, px: 1, py: 0.5, borderRadius: 1, bgcolor: isOriginal ? 'rgba(20,20,20,0.82)' : 'rgba(43,127,255,0.9)', color: '#ffffff', fontSize: 12.5, pointerEvents: 'none', fontVariantNumeric: 'tabular-nums' }}>
          {isOriginal ? t('Original') : `${t(METHOD_WORD[method])} · ${levelWordOf(method, level)}${scale === 1 ? '' : ` · ${Math.round(scale * 100)}%`}${chosen?.size ? ` · ${sizeText(chosen.size)}` : ''}${chosen ? '' : ` · ${t('Making…')}`}`}
        </Box>
      </Box>
      <Box sx={{ flex: 'none', display: 'flex', alignItems: 'center', gap: 1, px: 1, py: 0.75, borderTop: 1, borderColor: 'divider', bgcolor: 'background.paper', minWidth: 0 }}>
        <Typography variant="body2" noWrap sx={{ flex: '1 1 0', minWidth: 0, fontVariantNumeric: 'tabular-nums' }}>
          {chosen && !chosen.problem
            ? `${t(METHOD_WORD[method])} · ${levelWordOf(method, level)}${chosen.colorCount && chosen.colorCount !== level ? ` (${t('{count} used', { count: chosen.colorCount })})` : ''} · ${chosen.width} x ${chosen.height} · ${sizeText(chosen.size)}${original ? ` · ${t('{percent} of the original', { percent: percentOf(chosen.size, original) })}` : ''}`
            : chosen?.problem ?? t('Making…')}
        </Typography>
        <Tooltip title={t('Hold to see the original at the same place (or hold Space)')} disableInteractive>
          <ButtonBase {...pressOriginal} sx={{ flex: 'none', display: 'flex', gap: 0.5, px: 1, height: 30, borderRadius: 1, border: 1, borderColor: 'divider', fontSize: 13, '&:active': { bgcolor: 'action.selected' } }}>
            <ImageOutlined sx={{ fontSize: 17 }} />{t('Original')}
          </ButtonBase>
        </Tooltip>
        <Tooltip title={readyWhy ? '' : replaceSaid} disableInteractive>
          <span>
            <ActionButton size="small" variant="contained" disableElevation icon={<SaveOutlined />} busyKey="compress" disabled={Boolean(readyWhy)} disabledWhy={readyWhy}
              onClick={() => compressApply(capture, chosen, 'replace')}>{t('Save in place')}</ActionButton>
          </span>
        </Tooltip>
        <ActionButton size="small" variant="outlined" icon={<SaveAsOutlined />} busyKey="compress" disabled={Boolean(readyWhy)} disabledWhy={readyWhy}
          onClick={() => compressApply(capture, chosen, 'new')}>{t('Save as a new image…')}</ActionButton>
        <ActionButton size="small" variant="text" icon={<CloseOutlined />} onClick={compressToggle}>{t('Close')}</ActionButton>
      </Box>
    </Box>
  );
});
