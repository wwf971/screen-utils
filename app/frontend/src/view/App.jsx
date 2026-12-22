// The editor (doc/scap_impl_ui.md#the-editor): the window of a classic desktop program. From the top:
// the menu bar, the toolbar of large buttons, the tools of drawing (while Draw is on), the tabs of the
// captures open, the image of the tab shown on its grey ground, the status bar. Every line of it is a
// general component of the Material UI kit (MenuBar, ToolRibbon, TabStrip, StatusBar); this file says
// what they hold: the commands of the app (command.js), each with the key bound to it now.
import { useEffect, useMemo, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Alert from '@mui/material/Alert';
import Box from '@mui/material/Box';
import Button from '@mui/material/Button';
import Divider from '@mui/material/Divider';
import IconButton from '@mui/material/IconButton';
import Menu from '@mui/material/Menu';
import MenuItem from '@mui/material/MenuItem';
import Snackbar from '@mui/material/Snackbar';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Tooltip from '@mui/material/Tooltip';
import Typography from '@mui/material/Typography';
import ArrowOutwardOutlined from '@mui/icons-material/ArrowOutwardOutlined';
import BorderColorOutlined from '@mui/icons-material/BorderColorOutlined';
import BrushOutlined from '@mui/icons-material/BrushOutlined';
import CircleOutlined from '@mui/icons-material/CircleOutlined';
import ContentCopyOutlined from '@mui/icons-material/ContentCopyOutlined';
import ContentCutOutlined from '@mui/icons-material/ContentCutOutlined';
import ContentPasteOutlined from '@mui/icons-material/ContentPasteOutlined';
import DeleteOutlined from '@mui/icons-material/DeleteOutlined';
import DriveFileMoveOutlined from '@mui/icons-material/DriveFileMoveOutlined';
import CompressOutlined from '@mui/icons-material/CompressOutlined';
import DrawOutlined from '@mui/icons-material/DrawOutlined';
import TableRowsOutlined from '@mui/icons-material/TableRowsOutlined';
import LinkOffOutlined from '@mui/icons-material/LinkOffOutlined';
import VideoSettingsOutlined from '@mui/icons-material/VideoSettingsOutlined';
import CropFreeOutlined from '@mui/icons-material/CropFreeOutlined';
import CropOutlined from '@mui/icons-material/CropOutlined';
import CropSquareOutlined from '@mui/icons-material/CropSquareOutlined';
import DesktopWindowsOutlined from '@mui/icons-material/DesktopWindowsOutlined';
import EditOutlined from '@mui/icons-material/EditOutlined';
import FolderOpenOutlined from '@mui/icons-material/FolderOpenOutlined';
import GridOnOutlined from '@mui/icons-material/GridOnOutlined';
import HorizontalRuleOutlined from '@mui/icons-material/HorizontalRuleOutlined';
import LooksOneOutlined from '@mui/icons-material/LooksOneOutlined';
import NearMeOutlined from '@mui/icons-material/NearMeOutlined';
import PhotoSizeSelectLargeOutlined from '@mui/icons-material/PhotoSizeSelectLargeOutlined';
import RedoOutlined from '@mui/icons-material/RedoOutlined';
import ReplayOutlined from '@mui/icons-material/ReplayOutlined';
import RestoreFromTrashOutlined from '@mui/icons-material/RestoreFromTrashOutlined';
import SaveOutlined from '@mui/icons-material/SaveOutlined';
import TimerOutlined from '@mui/icons-material/TimerOutlined';
import SettingsOutlined from '@mui/icons-material/SettingsOutlined';
import StopCircleOutlined from '@mui/icons-material/StopCircleOutlined';
import TitleOutlined from '@mui/icons-material/TitleOutlined';
import UndoOutlined from '@mui/icons-material/UndoOutlined';
import VideocamOutlined from '@mui/icons-material/VideocamOutlined';
import WebAssetOutlined from '@mui/icons-material/WebAssetOutlined';
import ZoomInOutlined from '@mui/icons-material/ZoomInOutlined';
import ZoomOutMapOutlined from '@mui/icons-material/ZoomOutMapOutlined';
import ZoomOutOutlined from '@mui/icons-material/ZoomOutOutlined';
import { ExportIcon, ImportIcon } from '@wwf971/react-comp-misc/mui';
import { ColorSwatchButton, ColorSwatches } from '@wwf971/react-comp-misc/mui/ColorSwatches.jsx';
import { LanguageButton } from '@wwf971/react-comp-misc/mui/LanguageButton.jsx';
import { MenuBar } from '@wwf971/react-comp-misc/mui/MenuBar.jsx';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { StatusBar } from '@wwf971/react-comp-misc/mui/StatusBar.jsx';
import { TabStrip } from '@wwf971/react-comp-misc/mui/TabStrip.jsx';
import { ToolRibbon } from '@wwf971/react-comp-misc/mui/ToolRibbon.jsx';
import { call, isWindow, pathReveal, windowInvoke, windowListen, windowTitleSet } from '../api.js';
import { commandRun, commandWhyNot, fileDeleteWhyNot, forgetWhyNot } from '../command.js';
import { LINE_WIDTH, MOSAIC_SIZE, PAINT, rectNormal } from '../draw/shape.js';
import { keyLabel, labelByApi, listenerMake, tableBuild } from '../hotkey.js';
import { language, LANGUAGE_LIST, t } from '../i18n.js';
import {
  COLOR_LIST, copy, drawToggle, sendAsk, pressModeSet, editKeptToggle, fileDelete, filesOpen, forget, historyCan, isMosaicShown, lineNoneWhyNot, styleApply, styleShownOf, textResizeSet, videoEditToggle, paste, save, tabRelease, languageChoose, sessionReload, sessionSet, start, store, tabActivate, tabClose, tabCloseAll, tabCloseOthers, tabMove, tabRename, tabRenameAsk, tabRestore, zoomOf, zoomSet, ZOOM_LIST,
} from '../store.js';
import { CaptureTable } from './CaptureTable.jsx';
import { CompressView } from './CompressView.jsx';
import { EditorCanvas } from './EditorCanvas.jsx';
import { SendDialog } from './SendDialog.jsx';
import { WhiteboardDialog } from './WhiteboardDialog.jsx';
import { DelayDialog } from './DelayDialog.jsx';
import { DataDirDialog } from './DataDirDialog.jsx';
import { EraserIcon } from './EraserIcon.jsx';
import { LassoIcon } from './LassoIcon.jsx';
import { ImportDialog } from './ImportDialog.jsx';
import { TrashDialog } from './TrashDialog.jsx';
import { RecordView } from './RecordView.jsx';
import { ResizeDialog } from './ResizeDialog.jsx';
import { SettingsDialog } from './SettingsDialog.jsx';

// The menu of a capture, on a right click of its tab, its image or its video (place: tab | canvas |
// record): what is done to the picture first where it was pressed, then its file, then its tab. Rename
// names both, typed on its tab (its file renamed with it, doc/scap_core.md#renaming). An entry is
// [label, act, why]: why, when it cannot be used now
function menuEntryList(capture, place) {
  if (!capture) {
    return [
      [t('Reopen the closed tab'), () => tabRestore(), store.session.closedList.length ? '' : t('No closed tab is left to reopen.')],
      [t('Trashbin…'), () => { store.dialog = { kind: 'trash' }; }, ''],
    ];
  }
  const isImage = capture.kind === 'image';
  const shapeCount = store.shapeIdSelectedList.length;
  const onPicture = place === 'canvas' ? [
    [shapeCount ? t('Copy the shapes') : t('Copy the image'), () => copy(), ''],
    [t('Paste'), () => paste(), ''],
    null,
  ] : [];
  const fileWhy = !capture.saved?.path ? t('It is not saved yet.') : capture.isFileFound === false ? t('Its file is no longer there.') : '';
  return [
    ...onPicture,
    ...(isImage ? [
      [t('Save'), () => save(capture.id), !capture.isDirty && !capture.deleted ? t('Nothing changed since it was saved.') : ''],
      [t('Save as…'), () => save(capture.id, { isAs: true }), ''],
    ] : []),
    [t('Rename'), () => tabRenameAsk(capture.id), ''],
    [t('Send to a folder…'), () => sendAsk([capture.id]), capture.kind === 'record' && capture.isFileFound === false ? t('Its file is no longer there.') : ''],
    [t('Show in folder'), () => pathReveal(capture.saved.path), fileWhy],
    [t('Copy the path'), () => navigator.clipboard.writeText(capture.saved.path), fileWhy],
    [t('Delete the saved file'), () => fileDelete(capture.id), fileDeleteWhyNot(capture)],
    [t('Forget'), () => forget(capture.id), forgetWhyNot(capture)],
    null,
    [t('Close the tab'), () => tabClose(capture.id), ''],
    [t('Release the tab'), () => tabRelease(capture.id), ''],
    [t('Close the other tabs'), () => tabCloseOthers(capture.id), store.session.tabList.length < 2 ? t('There is no other tab.') : ''],
    [t('Close all tabs'), () => tabCloseAll(), ''],
    null,
    [t('Reopen the closed tab'), () => tabRestore(), store.session.closedList.length ? '' : t('No closed tab is left to reopen.')],
    [t('Trashbin…'), () => { store.dialog = { kind: 'trash' }; }, ''],
  ];
}

// a time the core wrote (2026-12-12T02:25:22.004+09:00), as it is shown: 2026-12-12 02:25:22 +09
export function timeShow(text) {
  const found = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2}:\d{2})(?:\.\d+)?([+-]\d{2}):?(\d{2})$/.exec(String(text ?? ''));
  if (!found) return String(text ?? '');
  return `${found[1]} ${found[2]} ${found[3]}${found[4] === '00' ? '' : found[4]}`;
}

const TOOL_LIST = [
  ['select', 'Select', NearMeOutlined], ['rect', 'Rectangle', CropSquareOutlined], ['ellipse', 'Ellipse', CircleOutlined], ['line', 'Line', HorizontalRuleOutlined],
  ['arrow', 'Arrow', ArrowOutwardOutlined], ['pen', 'Pen', EditOutlined], ['lasso', 'Lasso', LassoIcon], ['highlight', 'Highlighter', BorderColorOutlined], ['text', 'Text', TitleOutlined],
  ['erase', 'Eraser', EraserIcon],
];
// the swatches of the paints that are no color: a mosaic (blocks of greys), none (a slash over white)
const MOSAIC_SWATCH = 'conic-gradient(#5f6b7a 25%, #c9ced6 0 50%, #8b95a3 0 75%, #eef0f3 0) 0 0 / 10px 10px';
const NONE_SWATCH = 'linear-gradient(to top right, transparent calc(50% - 1px), #e7000b calc(50% - 1px) calc(50% + 1px), transparent calc(50% + 1px)), #ffffff';
// what the eraser removes (store.eraseMode)
const ERASE_MODE_LIST = [['part', 'Part of a line'], ['shape', 'Whole shape']];
// how a text is drawn (store.style.textStyle): the outlined one is read over any picture
const TEXT_STYLE_LIST = [['outline', 'Outlined'], ['plain', 'Plain']];
// how a text follows its box resized (edit.textResize)
const TEXT_RESIZE_LIST = [['wrap', 'Lines broken', 'Its letters keep their size; the width of its box decides where its lines break.'], ['scale', 'Letters scaled', 'Its letters grow and shrink with its box.']];

// things of the drawing bar that stay together when it wraps (a word and its field, the colors and the
// fill): the bar breaks between them, never inside one
function BarGroup({ children }) {
  return <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75, flex: 'none' }}>{children}</Box>;
}

// the tools of drawing, their color and their width: a line under the toolbar while Draw is on, going
// on to a second line (and more) when the window is too narrow for it.
// With the eraser in hand it holds what the eraser has instead: what it removes, and its size. With
// shapes selected it shows theirs, and what is chosen changes them (styleApply): a text written is
// made larger or smaller here, as by the handles of its box
const DrawBar = observer(function DrawBar({ keyOf }) {
  return (
    <Box role="toolbar" aria-label={t('Drawing tools')} sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 2.5, rowGap: 0.5, flex: 'none', minHeight: 40, px: 1, py: 0.5, borderTop: 1, borderColor: 'divider', bgcolor: 'background.paper', minWidth: 0 }}>
      <ToggleButtonGroup size="small" exclusive value={store.tool} onChange={(event, value) => { if (value) commandRun(`tool/${value}`); }} aria-label={t('Tool')}>
        {TOOL_LIST.map(([id, word, ToolIcon]) => (
          <ToggleButton key={id} value={id} aria-label={t(word)} sx={{ px: '7px !important', height: '28px !important' }} onMouseDown={(event) => event.preventDefault()}>
            <Tooltip title={keyOf(`tool/${id}`) ? `${t(word)} (${keyOf(`tool/${id}`)})` : t(word)} disableInteractive><ToolIcon sx={{ fontSize: 18 }} /></Tooltip>
          </ToggleButton>
        ))}
      </ToggleButtonGroup>
      {/* what a press on a drawing does with a tool in hand (edit.mode): both sides in sight */}
      <BarGroup>
      <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Pressing a drawing')}</Typography>
      <ToggleButtonGroup size="small" exclusive value={store.isEveryday ? 'everyday' : 'precise'} onChange={(event, value) => { if (value) pressModeSet(value); }} aria-label={t('Pressing a drawing')} sx={{ flex: 'none' }}>
        {[['everyday', 'Selects it', 'Pressed on or near a drawing, a tool selects it instead of drawing (a drag moves it); it draws where nothing is drawn.'], ['precise', 'Draws', 'A tool draws wherever it is pressed, over a drawing too; Select alone selects.']].map(([id, word, said]) => (
          <ToggleButton key={id} value={id} sx={{ px: '8px !important', height: '28px !important', whiteSpace: 'nowrap', textTransform: 'none' }} onMouseDown={(event) => event.preventDefault()}>
            <Tooltip describeChild title={`${t(said)}${keyOf('edit/pressMode') ? ` (${keyOf('edit/pressMode')})` : ''}`} disableInteractive><span>{t(word)}</span></Tooltip>
          </ToggleButton>
        ))}
      </ToggleButtonGroup>
      </BarGroup>
      {store.tool === 'erase' ? (
        <>
          <ToggleButtonGroup size="small" exclusive value={store.eraseMode} onChange={(event, value) => { if (value) store.eraseMode = value; }} aria-label={t('What the eraser removes')}>
            {ERASE_MODE_LIST.map(([id, word]) => (
              <ToggleButton key={id} value={id} sx={{ px: '8px !important', height: '28px !important', whiteSpace: 'nowrap' }} onMouseDown={(event) => event.preventDefault()}>
                <Tooltip describeChild title={id === 'part' ? t('A line is cut where the eraser passes. A text, a highlighted area and a filled area are left as they are.') : t('A shape the eraser touches is removed whole.')} disableInteractive><span>{t(word)}</span></Tooltip>
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
          <BarGroup>
            <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Eraser size')}</Typography>
            <NumberField ariaLabel={t('Eraser size')} value={store.style.eraser} min={2} max={200} onChange={(value) => { if (value !== '') store.style.eraser = value; }} sx={{ width: 96, flex: 'none' }} />
          </BarGroup>
        </>
      ) : (
        <>
          {/* the paint of a line: a color, a mosaic, none (an area showing its fill alone) */}
          <BarGroup>
          <ColorSwatches label={t('Color')} colorList={COLOR_LIST} value={styleShownOf('color')} onChoose={(color) => styleApply({ color })}
            specialList={[
              { value: PAINT.mosaic, label: t('Mosaic'), background: MOSAIC_SWATCH, disabledWhy: store.tool === 'highlight' && !store.shapeIdSelectedList.length ? t('A highlighter is a color seen through: it has no mosaic.') : '' },
              { value: PAINT.none, label: t('No line'), background: NONE_SWATCH, disabledWhy: lineNoneWhyNot() },
            ]} sx={{ flexWrap: 'nowrap' }} />
          {/* the paint of an area: none, a color, a mosaic */}
          <ColorSwatchButton label={t('Fill')} title={t('Fill: of a rectangle, an ellipse, a closed lasso')} colorList={COLOR_LIST} value={styleShownOf('fill')} onChoose={(fill) => styleApply({ fill })}
            specialList={[{ value: PAINT.none, label: t('No fill'), background: NONE_SWATCH, isFirst: true }, { value: PAINT.mosaic, label: t('Mosaic'), background: MOSAIC_SWATCH }]} />
          </BarGroup>
          <BarGroup>
            <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Line width')}</Typography>
            <NumberField ariaLabel={t('Line width')} value={styleShownOf('width')} {...LINE_WIDTH} onChange={(value) => { if (value !== '') styleApply({ width: value }); }} sx={{ width: 116, flex: 'none' }} />
          </BarGroup>
          {isMosaicShown() ? (
            <BarGroup>
              <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Mosaic size')}</Typography>
              <NumberField ariaLabel={t('Mosaic size')} value={styleShownOf('mosaicSize')} min={MOSAIC_SIZE.min} max={MOSAIC_SIZE.max} step={MOSAIC_SIZE.step} onChange={(value) => { if (value !== '') styleApply({ mosaicSize: Math.round(value) }); }} sx={{ width: 96, flex: 'none' }} />
            </BarGroup>
          ) : null}
          <BarGroup>
          <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Text size')}</Typography>
          <NumberField ariaLabel={t('Text size')} value={styleShownOf('size')} min={4} max={400} onChange={(value) => { if (value !== '') styleApply({ size: value }); }} sx={{ width: 96, flex: 'none' }} />
          <ToggleButtonGroup size="small" exclusive value={styleShownOf('textStyle') ?? 'outline'} onChange={(event, value) => { if (value) styleApply({ textStyle: value }); }} aria-label={t('Text style')} sx={{ flex: 'none' }}>
            {TEXT_STYLE_LIST.map(([id, word]) => (
              <ToggleButton key={id} value={id} sx={{ px: '8px !important', height: '28px !important', whiteSpace: 'nowrap' }} onMouseDown={(event) => event.preventDefault()}>
                <Tooltip describeChild title={id === 'outline' ? t('A white edge and a soft shadow around the letters: read over any picture.') : t('The letters alone, in their color.')} disableInteractive>
                  <Box component="span" sx={id === 'outline' ? { fontWeight: 700, color: '#e7000b', WebkitTextStroke: '3px #ffffff', paintOrder: 'stroke fill', textShadow: '0 1px 2px rgba(0,0,0,0.45)' } : undefined}>{t(word)}</Box>
                </Tooltip>
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
          </BarGroup>
          <BarGroup>
          <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none' }}>{t('Text box resized')}</Typography>
          <ToggleButtonGroup size="small" exclusive value={store.valueOf('edit.textResize') === 'scale' ? 'scale' : 'wrap'} onChange={(event, value) => { if (value) textResizeSet(value); }} aria-label={t('Text box resized')} sx={{ flex: 'none' }}>
            {TEXT_RESIZE_LIST.map(([id, word, said]) => (
              <ToggleButton key={id} value={id} sx={{ px: '8px !important', height: '28px !important', whiteSpace: 'nowrap' }} onMouseDown={(event) => event.preventDefault()}>
                <Tooltip describeChild title={t(said)} disableInteractive><span>{t(word)}</span></Tooltip>
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
          </BarGroup>
        </>
      )}
    </Box>
  );
});

const EmptyPlace = observer(function EmptyPlace({ keyOf }) {
  const key = keyOf('capture/region');
  return (
    <Box sx={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', gap: 2, bgcolor: '#c8c8c8', color: '#333', '@media (prefers-color-scheme: dark)': { bgcolor: '#262626', color: '#ccc' } }}>
      <CropFreeOutlined sx={{ fontSize: 56, opacity: 0.55 }} />
      <Typography sx={{ fontSize: 15, textAlign: 'center', px: 3 }}>
        {key ? t('Press {key} anywhere to capture a rectangle of the screen.', { key }) : t('Capture a rectangle of the screen from the toolbar.')}
      </Typography>
      <Box sx={{ display: 'flex', gap: 1 }}>
        <Button variant="contained" startIcon={<CropFreeOutlined />} onClick={() => commandRun('capture/region')}>{t('Capture a rectangle')}</Button>
        <Button startIcon={<FolderOpenOutlined />} onClick={() => commandRun('file/open')} sx={{ bgcolor: 'background.paper' }}>{t('Open an image…')}</Button>
        <Button startIcon={<DrawOutlined />} onClick={() => commandRun('file/new')} sx={{ bgcolor: 'background.paper' }}>{t('New whiteboard…')}</Button>
      </Box>
    </Box>
  );
});

export const App = observer(function App() {
  const [tabMenu, tabMenuSet] = useState(null);
  useEffect(() => { start(); }, []);

  // the menu of the browser (back, reload, save as, print) is no menu of this app: a right click opens
  // the app's own where it has one, and nothing elsewhere; what is typed keeps its own
  useEffect(() => {
    const stop = (event) => { if (!event.target.closest?.('input, textarea, [contenteditable="true"]')) event.preventDefault(); };
    window.addEventListener('contextmenu', stop);
    return () => window.removeEventListener('contextmenu', stop);
  }, []);

  const table = useMemo(() => tableBuild(store.hotkey), [store.hotkey]);
  const keyByApi = useMemo(() => labelByApi(table, store.hotkey.isMac), [table]);
  const keyOf = (api) => keyByApi.get(api) ?? '';

  // every key pressed in the window is offered to the keyboard maps
  useEffect(() => {
    const listener = listenerMake({
      tableGet: () => table,
      commandRun,
      context: () => {
        const element = document.activeElement;
        const textFocused = Boolean(element && (element.tagName === 'INPUT' || element.tagName === 'TEXTAREA' || element.isContentEditable));
        return { textFocused, dialogOpen: Boolean(store.dialog) || Boolean(document.querySelector('.MuiDialog-root, .MuiPopover-root')) };
      },
    });
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, [table]);

  // what the window tells the page: a capture taken by a key of the system, a command of the tray, a recording
  useEffect(() => {
    const stopList = [
      windowListen('scap:session', (payload) => sessionSet(payload?.session)),
      windowListen('scap:command', (payload) => commandRun(payload.api, payload.params)),
      // a setting changed outside the page (the delay, in the tray)
      windowListen('scap:config', (payload) => { if (payload?.value) store.config = payload; }),
      windowListen('scap:record', (payload) => { store.recording = payload ?? null; }),
      // files dragged over the window: marked while they are over it, opened as tabs when let go
      windowListen('scap:drop', (payload) => {
        store.isDropOver = payload?.state === 'over';
        if (payload?.state === 'drop' && payload.pathList?.length) filesOpen(payload.pathList);
      }),
      windowListen('scap:notice', (payload) => store.noticeSet(payload.tone, t(payload.text, { path: payload.path }), payload.path ? { label: t('Show in folder'), act: () => pathReveal(payload.path) } : undefined)),
    ];
    // the editor back in sight: the tabs are the core's, read again (a capture may have been taken while it was away)
    const again = () => { if (document.visibilityState === 'visible') sessionReload().catch(() => {}); };
    window.addEventListener('focus', again);
    document.addEventListener('visibilitychange', again);
    return () => {
      stopList.forEach((stop) => stop.then((off) => off()));
      window.removeEventListener('focus', again);
      document.removeEventListener('visibilitychange', again);
    };
  }, []);

  // the tray says its commands in the language of the editor
  useEffect(() => {
    if (!store.isReady) return;
    const wordByApi = Object.fromEntries(store.hotkey.commandList.map((command) => [command.api, t(command.title)]));
    // the menu of the delay: the window puts the seconds in
    Object.assign(wordByApi, { delay: t('Delay'), 'delay/none': t('No delay'), 'delay/after': t('After {seconds} s'), 'delay/custom': t('Custom delay…'), 'delay/customSet': t('Custom delay ({seconds} s)…') });
    windowInvoke('tray_words_set', { wordByApi }).catch(() => {});
  }, [store.isReady, language.id]);

  // in a browser the state of a recording is asked: no window tells it
  useEffect(() => {
    if (isWindow || !store.recording) return undefined;
    const timer = setInterval(async () => { store.recording = await call('record/state'); }, 500);
    return () => clearInterval(timer);
  }, [Boolean(store.recording)]);

  const active = store.active;
  useEffect(() => { windowTitleSet(active ? `${active.name} - Screen Capture` : 'Screen Capture'); }, [active?.id, active?.name]);

  if (store.failure) return <Box sx={{ p: 3 }}><Alert severity="error">{t('The app could not start: {message}', { message: store.failure })}</Alert></Box>;
  if (!store.isReady) return null;

  const can = historyCan(active);
  const whyOf = (api) => (api === 'edit/undo' ? (can.undo ? '' : t('Nothing to undo.')) : api === 'edit/redo' ? (can.redo ? '' : t('Nothing to redo.')) : commandWhyNot(api));
  // an entry of a menu: a command by its name, with its key and why it cannot be run now
  const entry = (api, label, extra = {}) => ({ id: api, label: t(label), keyLabel: keyOf(api), isDisabled: Boolean(whyOf(api)), disabledWhy: whyOf(api), act: () => commandRun(api), ...extra });
  const line = { kind: 'divider' };
  const isRecording = Boolean(store.recording);
  const zoom = zoomOf(active);
  const isImage = active?.kind === 'image';
  const hasShapeSelected = store.shapeIdSelectedList.length > 0;
  // screenshots taken with the editor left in sight (capture.isWindowHidden off)
  const isEditorKept = store.valueOf('capture.isWindowHidden') === false;
  // the delay before a screenshot (capture.delaySeconds), the one set ticked
  const delay = store.delaySeconds;
  const delayList = store.info?.delayList ?? [];
  const isDelayCustom = delay > 0 && !delayList.includes(delay);
  const delayEntryList = [
    ...[0, ...delayList].map((seconds) => ({ id: `delay-${seconds}`, label: seconds ? t('After {seconds} s', { seconds }) : t('No delay'), isChecked: delay === seconds, act: () => commandRun('capture/delay', { seconds }) })),
    { id: 'delay-custom', label: isDelayCustom ? t('Custom delay ({seconds} s)…', { seconds: delay }) : t('Custom delay…'), keyLabel: keyOf('capture/delay'), isChecked: isDelayCustom, act: () => commandRun('capture/delay') },
  ];
  // a PNG saved keeps its drawing, to be edited again when it is opened (save.isEditKept)
  const isEditKept = store.valueOf('save.isEditKept') === true;
  const editKeptEntry = { id: 'edit-kept', label: t('Keep the drawing editable in saved PNGs'), isChecked: isEditKept, act: editKeptToggle };
  const trashCount = store.session.trashList?.length ?? 0;

  // what is done to the rectangle selected: a shape made over it (the toolbar's Mosaic and its menu)
  const selectionActEntryList = [
    entry('edit/mosaic', 'Mosaic the selection', { Icon: GridOnOutlined }), entry('edit/cover', 'Cover the selection with the color'),
    entry('edit/frame', 'Frame the selection'), entry('edit/highlight', 'Highlight the selection'),
  ];
  const menuList = [
    { id: 'file', label: t('File'), itemList: [
      entry('file/open', 'Open an image…', { Icon: FolderOpenOutlined }), entry('file/new', 'New whiteboard…', { Icon: DrawOutlined }), line,
      entry('file/save', 'Save', { Icon: SaveOutlined }), entry('file/saveAs', 'Save as…'), entry('file/saveAll', 'Save all'), editKeptEntry, entry('file/reveal', 'Show in folder'),
      entry('file/send', 'Send to a folder…', { Icon: DriveFileMoveOutlined }),
      entry('file/delete', 'Delete the saved file', { Icon: DeleteOutlined }), entry('file/forget', 'Forget', { Icon: LinkOffOutlined }), line,
      entry('settings/open', 'Settings…', { Icon: SettingsOutlined }), entry('settings/export', 'Export the settings…', { Icon: ExportIcon }), entry('settings/import', 'Import settings…', { Icon: ImportIcon }), line,
      entry('app/quit', 'Quit'),
    ] },
    { id: 'capture', label: t('Capture'), itemList: [
      entry('capture/region', 'Capture a rectangle', { Icon: CropFreeOutlined }), entry('capture/screen', 'Capture the screen', { Icon: DesktopWindowsOutlined }),
      entry('capture/window', 'Capture the window in front', { Icon: WebAssetOutlined }), entry('capture/repeat', 'Capture the last rectangle again', { Icon: ReplayOutlined }), line,
      { id: 'delay', label: t('Delay'), Icon: TimerOutlined, keyLabel: delay ? t('{seconds} s', { seconds: delay }) : '', itemList: delayEntryList },
      entry('capture/editorKept', 'Keep the editor in sight while capturing', { isChecked: isEditorKept }), line,
      entry('record/toggle', isRecording ? 'Stop recording' : 'Record a rectangle', { Icon: isRecording ? StopCircleOutlined : VideocamOutlined }),
      entry('record/pause', store.recording?.isPaused ? 'Go on recording' : 'Pause recording'),
    ] },
    { id: 'edit', label: t('Edit'), itemList: [
      entry('edit/undo', 'Undo', { Icon: UndoOutlined }), entry('edit/redo', 'Redo', { Icon: RedoOutlined }), line,
      entry('edit/cut', 'Cut the shapes', { Icon: ContentCutOutlined }),
      entry('edit/copy', hasShapeSelected ? 'Copy the shapes' : 'Copy the image', { Icon: ContentCopyOutlined }),
      entry('edit/paste', 'Paste', { Icon: ContentPasteOutlined }), line,
      entry('edit/crop', 'Crop to the selection', { Icon: CropOutlined }), entry('edit/resize', 'Resize…', { Icon: PhotoSizeSelectLargeOutlined }), entry('edit/delete', 'Delete what is selected'),
      { id: 'selection-act', label: t('On the selection'), itemList: selectionActEntryList }, 
      entry('edit/deselect', 'Select nothing'), line,
      { id: 'draw', label: t('Draw'), itemList: TOOL_LIST.map(([id, word, ToolIcon]) => ({ id, label: t(word), Icon: ToolIcon, keyLabel: keyOf(`tool/${id}`), isChecked: store.tool === id ? true : undefined, act: () => commandRun(`tool/${id}`) })) },
    ] },
    { id: 'view', label: t('View'), itemList: [
      entry('view/zoomIn', 'Zoom in', { Icon: ZoomInOutlined }), entry('view/zoomOut', 'Zoom out', { Icon: ZoomOutOutlined }), entry('view/zoomActual', 'Zoom 100%'), entry('view/zoomFit', 'Fit the window'), line,
      entry('view/table', 'Captures as a table', { Icon: TableRowsOutlined, isChecked: store.isTableShown }),
      entry('view/compress', 'Compress the picture', { Icon: CompressOutlined, isChecked: store.isCompressShown }), line,
      { id: 'draw-bar', label: t('Drawing tools'), isChecked: store.isDrawShown, act: drawToggle },
      entry('view/videoEdit', 'Edit the video', { Icon: VideoSettingsOutlined, isChecked: store.isVideoEditShown }),
    ] },
    { id: 'tab', label: t('Tab'), itemList: [
      entry('tab/rename', 'Rename'), line,
      entry('tab/close', 'Close the tab'), entry('tab/release', 'Release the tab'), entry('tab/closeOthers', 'Close the other tabs'), entry('tab/closeAll', 'Close all tabs'), line,
      entry('tab/restore', 'Reopen the closed tab'),
      { id: 'closed', label: t('Closed tabs'), isDisabled: !store.session.closedList.length, disabledWhy: t('No closed tab is left to reopen.'),
        itemList: store.session.closedList.slice(0, 20).map((closed) => ({ id: closed.id, label: closed.name, keyLabel: timeShow(closed.time).slice(5, 16), act: () => tabRestore(closed.id) })) },
      entry('tab/trash', 'Trashbin…', { keyLabel: store.session.trashList?.length ? String(store.session.trashList.length) : keyOf('tab/trash') }),
      line, entry('tab/next', 'Next tab'), entry('tab/previous', 'Previous tab'),
    ] },
  ];

  // a button of the toolbar: a command, greyed out with its reason
  const button = (api, label, Icon, color, extra = {}) => ({ id: api, label: t(label), Icon, color, title: keyOf(api) ? `${t(label)} (${keyOf(api)})` : undefined, isDisabled: Boolean(whyOf(api)), disabledWhy: whyOf(api), act: () => commandRun(api), ...extra });
  const ribbonList = [
    button('file/open', 'Open', FolderOpenOutlined, '#d8910a'),
    // a new picture of one color to draw on
    button('file/new', 'Whiteboard', DrawOutlined, '#00a63e', { title: `${t('New whiteboard…')}${keyOf('file/new') ? ` (${keyOf('file/new')})` : ''}` }),
    // the button asks where (Save as): Save itself is Ctrl+S, and the first entry of its menu
    button('file/saveAs', 'Save as', SaveOutlined, '#2b7fff', { menuList: [entry('file/save', 'Save'), entry('file/saveAs', 'Save as…'), entry('file/saveAll', 'Save all'), editKeptEntry, line, entry('file/reveal', 'Show in folder'), entry('file/send', 'Send to a folder…', { Icon: DriveFileMoveOutlined }), entry('file/delete', 'Delete the saved file', { Icon: DeleteOutlined }), entry('file/forget', 'Forget', { Icon: LinkOffOutlined })] }),
    // what is sent to a folder: the tab shown, or the rows selected in the table
    button('file/send', 'Send to', DriveFileMoveOutlined, '#d8910a', { title: `${t('Send to a folder…')}${keyOf('file/send') ? ` (${keyOf('file/send')})` : ''}` }),
    line,
    // the delay set stands on the button: a screenshot that waits is no surprise
    button('capture/region', 'Rectangle', CropFreeOutlined, '#171717', { badge: delay ? t('{seconds} s', { seconds: delay }) : 0,
      ...(delay ? { title: `${t('Capture a rectangle')}${keyOf('capture/region') ? ` (${keyOf('capture/region')})` : ''}: ${t('After {seconds} s', { seconds: delay })}` } : {}), menuList: [
      entry('capture/region', 'Capture a rectangle', { Icon: CropFreeOutlined }), entry('capture/screen', 'Capture the screen', { Icon: DesktopWindowsOutlined }),
      entry('capture/window', 'Capture the window in front', { Icon: WebAssetOutlined }), entry('capture/repeat', 'Capture the last rectangle again', { Icon: ReplayOutlined }), line,
      ...delayEntryList, line,
      entry('capture/editorKept', 'Keep the editor in sight while capturing', { isChecked: isEditorKept }),
    ] }),
    button('record/toggle', isRecording ? 'Stop' : 'Record', isRecording ? StopCircleOutlined : VideocamOutlined, '#e7000b', { isPressed: isRecording }),
    line,
    button('view/zoomIn', 'Zoom in', ZoomInOutlined, '#2b7fff'),
    button('view/zoomOut', 'Zoom out', ZoomOutOutlined, '#2b7fff'),
    button('view/table', 'Table', TableRowsOutlined, '#2b7fff', { isPressed: store.isTableShown, title: `${t('Captures as a table')}${keyOf('view/table') ? ` (${keyOf('view/table')})` : ''}` }),
    button('view/zoomActual', '100%', LooksOneOutlined, '#2b7fff', { menuList: [
      entry('view/zoomFit', 'Fit the window', { Icon: ZoomOutMapOutlined }), line,
      ...ZOOM_LIST.map((one) => ({ id: `zoom-${one}`, label: `${Math.round(one * 100)}%`, isDisabled: !isImage, isChecked: isImage && Math.abs(zoom - one) < 0.001 ? true : undefined, act: () => zoomSet(one) })),
    ] }),
    line,
    { id: 'draw', label: t('Draw'), Icon: BrushOutlined, color: '#00a63e', isPressed: store.isDrawShown, isDisabled: !isImage, disabledWhy: whyOf('edit/resize'), act: drawToggle },
    button('view/videoEdit', 'Edit', VideoSettingsOutlined, '#00a63e', { isPressed: store.isVideoEditShown && !isImage }),
    button('edit/resize', 'Resize', PhotoSizeSelectLargeOutlined, '#7c3aed'),
    // a mode, as Draw is: the picture made smaller in several ways, compared closely, one saved
    button('view/compress', 'Compress', CompressOutlined, '#7c3aed', { isPressed: store.isCompressShown && isImage, title: `${t('Compress the picture')}${keyOf('view/compress') ? ` (${keyOf('view/compress')})` : ''}` }),
    button('edit/crop', 'Crop', CropOutlined, '#7c3aed'),
    button('edit/mosaic', 'Mosaic', GridOnOutlined, '#7c3aed', { menuList: [...selectionActEntryList, line, entry('edit/crop', 'Crop to the selection', { Icon: CropOutlined }), entry('edit/copy', 'Copy the selection', { Icon: ContentCopyOutlined })] }),
    line,
    button('edit/copy', 'Copy', ContentCopyOutlined, '#555f6d', hasShapeSelected ? { title: `${t('Copy the shapes')}${keyOf('edit/copy') ? ` (${keyOf('edit/copy')})` : ''}` } : {}),
    button('edit/paste', 'Paste', ContentPasteOutlined, '#555f6d'),
    line,
    // the captures released while no file held them, waiting to be restored (and how many)
    button('tab/trash', 'Trashbin', RestoreFromTrashOutlined, '#e17100', { badge: trashCount,
      title: `${t('Trashbin')}: ${t('{count} waiting to be restored', { count: trashCount })}${keyOf('tab/trash') ? ` (${keyOf('tab/trash')})` : ''}` }),
    button('settings/open', 'Settings', SettingsOutlined, '#555f6d'),
  ];

  const selection = store.selection ? rectNormal(store.selection) : null;
  const cellList = [
    { id: 'index', width: 84, text: active ? `${store.activeIndex + 1} / ${store.session.tabList.length}` : '0 / 0', title: t('Which tab of how many') },
    { id: 'size', width: 150, text: active ? `${t('Size')}: ${active.width} x ${active.height}` : `${t('Size')}: —` },
    { id: 'zoom', width: 104, text: isImage ? `${t('Zoom')}: ${Math.round(zoom * 100)}%` : `${t('Zoom')}: —` },
    ...(selection ? [{ id: 'selection', width: 200, text: `${t('Selection')}: ${selection.w} x ${selection.h}`, title: `${selection.x}, ${selection.y}` }] : []),
    ...(isRecording ? [{ id: 'recording', width: 190, tone: 'error', text: `${store.recording.isPaused ? t('Recording paused') : t('Recording')} ${new Date(store.recording.timeMs ?? 0).toISOString().slice(14, 19)}` }] : []),
    // the path the capture is saved to, marked as its tab is while it holds what no file holds
    !active ? { id: 'path', isGrow: true, text: '' }
      : active.saved?.path
        ? { id: 'path', isGrow: true, isMarked: active.isDirty, text: active.isFileFound === false ? `${active.saved.path} (${t('no longer there')})` : active.isDirty ? `${active.saved.path} (${t('changed since')})` : active.saved.path,
          title: active.isFileFound === false ? t('Save writes it again where it was.') : t('Show in folder'), onClick: active.isFileFound === false ? undefined : () => pathReveal(active.saved.path) }
        : active.deleted?.path
          ? { id: 'path', isGrow: true, isMarked: active.kind === 'image', text: t('File deleted: {path}', { path: active.deleted.path }), title: active.kind === 'image' ? t('Save writes it again where it was.') : undefined }
          : { id: 'path', isGrow: true, isMarked: active.kind === 'image', text: t('Not saved') },
    ...(active ? [{ id: 'time', width: 190, text: timeShow(active.time), title: t('When it was taken') }] : []),
  ];

  const chromeSx = { bgcolor: 'background.paper' };
  const tabOfMenu = tabMenu ? store.session.tabList.find((tab) => tab.id === tabMenu.id) : null;
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', height: '100%', minHeight: 0 }}>
      <MenuBar menuList={menuList} label={t('Menu')} sx={{ ...chromeSx, borderBottom: 1, borderColor: 'divider' }}
        end={<LanguageButton languageList={LANGUAGE_LIST.filter((one) => one.id !== 'auto').map((one) => ({ code: one.id, label: one.label, short: one.short }))} code={language.id} onChoose={languageChoose} sx={{ mr: 0.5 }} />}
        after={[['edit/undo', 'Undo', UndoOutlined], ['edit/redo', 'Redo', RedoOutlined]].map(([api, word, ItemIcon]) => (
          <Tooltip key={api} title={whyOf(api) || (keyOf(api) ? `${t(word)} (${keyOf(api)})` : t(word))} disableInteractive>
            <span><IconButton size="small" aria-label={t(word)} disabled={Boolean(whyOf(api))} onMouseDown={(event) => event.preventDefault()} onClick={() => commandRun(api)} sx={{ width: 24, height: 22, borderRadius: '4px', color: 'info.main' }}><ItemIcon sx={{ fontSize: 17 }} /></IconButton></span>
          </Tooltip>
        ))} />
      <ToolRibbon itemList={ribbonList} label={t('Toolbar')} moreLabel={t('More')}
        sx={{ borderBottom: 1, borderColor: 'divider', background: (theme) => `linear-gradient(to bottom, ${(theme.vars || theme).palette.background.paper}, ${(theme.vars || theme).palette.background.default})` }} />
      {store.isDrawShown && isImage && !store.isTableShown && !store.isCompressShown ? <DrawBar keyOf={keyOf} /> : null}
      <TabStrip label={t('Captures')} activeId={store.session.activeId} onActivate={(id) => { store.isTableShown = false; tabActivate(id); }} onClose={tabClose} onReorder={tabMove} closeLabel={t('Close the tab')}
        onMenu={(id, at) => tabMenuSet({ id, ...at, place: 'tab' })}
        onRename={tabRename} renameAskId={store.renameAskId} onRenameEnd={() => { store.renameAskId = ''; }}
        tabList={store.session.tabList.map((tab) => ({ id: tab.id, label: tab.name, isMarked: tab.isDirty, Icon: tab.kind === 'record' ? VideocamOutlined : undefined,
          title: `${tab.name}\n${tab.width} x ${tab.height} · ${timeShow(tab.time)}${tab.saved?.path ? `\n${tab.saved.path}` : tab.deleted?.path ? `\n${t('File deleted: {path}', { path: tab.deleted.path })}` : ''}` }))}
        sx={{ bgcolor: 'background.default' }} />
      <Box sx={{ position: 'relative', flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }}>
        {store.isTableShown ? <CaptureTable />
          : !active ? <EmptyPlace keyOf={keyOf} />
          : isImage && store.isCompressShown ? <CompressView key={active.id} capture={active} />
          : isImage ? <EditorCanvas key={active.id} capture={active} onMenu={(at) => tabMenuSet({ id: active.id, ...at, place: 'canvas' })} />
            : <RecordView key={active.id} capture={active} onMenu={(at) => tabMenuSet({ id: active.id, ...at, place: 'record' })} />}
        {store.isDropOver ? (
          // files held over the window: where they will open
          <Box aria-live="polite" sx={{ position: 'absolute', inset: 8, zIndex: 5, pointerEvents: 'none', display: 'flex', alignItems: 'center', justifyContent: 'center', border: '2px dashed', borderColor: 'info.main', borderRadius: 2, bgcolor: 'rgba(43,127,255,0.10)' }}>
            <Typography sx={{ px: 2, py: 1, borderRadius: 1, bgcolor: 'background.paper', boxShadow: 2, fontSize: 15 }}>{t('Let go to open as tabs (PNG, JPEG, WebP, BMP)')}</Typography>
          </Box>
        ) : null}
      </Box>
      <StatusBar label={t('Status')} cellList={cellList} sx={chromeSx} />

      <Menu open={Boolean(tabMenu)} onClose={() => tabMenuSet(null)} anchorReference="anchorPosition" anchorPosition={tabMenu ? { top: tabMenu.y, left: tabMenu.x } : undefined} slotProps={{ list: { dense: true } }}>
        {menuEntryList(tabOfMenu, tabMenu?.place).map((one, index) => (one
          // an entry that cannot be used now stays readable and says why under the pointer
          ? <MenuItem key={one[0]} aria-disabled={Boolean(one[2]) || undefined} title={one[2] || undefined} onClick={() => { if (one[2]) return; tabMenuSet(null); one[1](); }}
            sx={{ fontSize: 13, minHeight: 28, ...(one[2] ? { color: 'text.disabled', cursor: 'default', '&:hover': { bgcolor: 'transparent' } } : {}) }}>{one[0]}</MenuItem>
          : <Divider key={`line-${index}`} sx={{ my: '4px !important' }} />))}
      </Menu>

      {store.dialog?.kind === 'settings' ? <SettingsDialog tab={store.dialog.tab} onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'resize' && isImage ? <ResizeDialog capture={active} onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'delay' ? <DelayDialog onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'import' ? <ImportDialog plan={store.dialog.plan} onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'trash' ? <TrashDialog onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'dataDir' ? <DataDirDialog onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'whiteboard' ? <WhiteboardDialog onClose={() => { store.dialog = null; }} /> : null}
      {store.dialog?.kind === 'send' ? <SendDialog idList={store.dialog.idList} onClose={() => { store.dialog = null; }} /> : null}

      <Snackbar open={Boolean(store.notice)} autoHideDuration={store.notice?.tone === 'error' ? 9000 : 4500} onClose={(event, reason) => { if (reason !== 'clickaway') store.noticeSet(null); }}
        anchorOrigin={{ vertical: 'bottom', horizontal: 'left' }} sx={{ mb: 3 }} key={store.notice?.at}>
        {store.notice ? (
          <Alert severity={store.notice.tone === 'error' ? 'error' : store.notice.tone === 'success' ? 'success' : 'info'} variant="outlined" onClose={() => store.noticeSet(null)}
            sx={{ bgcolor: 'background.paper', maxWidth: 640, alignItems: 'center', '& .MuiAlert-message': { overflowWrap: 'anywhere' } }}
            action={store.notice.action ? <Button size="small" variant="text" onClick={() => store.notice.action.act()} sx={{ whiteSpace: 'nowrap' }}>{store.notice.action.label}</Button> : undefined}>
            {store.notice.text}
          </Alert>
        ) : <span />}
      </Snackbar>
    </Box>
  );
});
