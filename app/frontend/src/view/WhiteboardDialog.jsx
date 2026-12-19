// A whiteboard made (doc/scap_impl_ui.md#a-whiteboard; File › New whiteboard…): a new picture of one
// color, a grid on it when asked, opened as a tab with the pen in hand. Its size typed, or taken from a
// list of the usual ones (this screen, the sizes of screens and videos, A4 as printed at 150 dpi, the
// tab shown); a picture of what it will be beside them.
import { useEffect, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Typography from '@mui/material/Typography';
import DrawOutlined from '@mui/icons-material/DrawOutlined';
import { FormDialog, SelectField } from '@wwf971/react-comp-misc/mui';
import { ColorSwatches } from '@wwf971/react-comp-misc/mui/ColorSwatches.jsx';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { call } from '../api.js';
import { t } from '../i18n.js';
import { store, whiteboardMake } from '../store.js';

// the grounds a board is usually of: white, paper, grey, dark, a chalkboard's green, a blueprint's blue
const GROUND_LIST = ['#ffffff', '#f7f5ee', '#e8eaed', '#1e1e1e', '#173d2f', '#0f2a4a'];
const SIDE = { min: 16, max: 16384 };
const PRESET_LIST = [
  ['1920x1080', 'Full HD', 1920, 1080], ['1280x720', 'HD', 1280, 720], ['2560x1440', 'QHD', 2560, 1440], ['3840x2160', '4K', 3840, 2160],
  ['1080x1080', 'Square', 1080, 1080], ['1240x1754', 'A4 portrait (150 dpi)', 1240, 1754], ['1754x1240', 'A4 landscape (150 dpi)', 1754, 1240],
];

// whether a color is dark: what is drawn on it is better light
export const isDark = (color) => {
  const hex = String(color).replace('#', '');
  const [r, g, b] = [0, 2, 4].map((at) => parseInt(hex.slice(at, at + 2), 16) || 0);
  return r * 299 + g * 587 + b * 114 < 128000;
};

export const WhiteboardDialog = observer(function WhiteboardDialog({ onClose }) {
  const board = store.whiteboard;
  const [screen, screenSet] = useState(null);
  useEffect(() => {
    call('screen/list').then((answer) => {
      const list = answer.screenList ?? [];
      const primary = list.find((one) => one.isPrimary) ?? list[0];
      if (primary?.rect) screenSet({ width: primary.rect.width, height: primary.rect.height });
    }).catch(() => {});
  }, []);
  const active = store.active?.kind === 'image' ? store.active : null;
  const optionList = [
    ...(screen ? [{ value: `screen|${screen.width}x${screen.height}`, label: `${t('This screen')} · ${screen.width} x ${screen.height}` }] : []),
    ...PRESET_LIST.map(([key, word, width, height]) => ({ value: key, label: `${t(word)} · ${width} x ${height}` })),
    ...(active ? [{ value: `tab|${active.width}x${active.height}`, label: `${t('The size of the tab shown')} · ${active.width} x ${active.height}` }] : []),
    { value: 'custom', label: t('Its own size') },
  ];
  const sizeOf = (value) => /(\d+)x(\d+)$/.exec(value);
  // the choice of the list as the size typed says it
  const chosen = optionList.find((option) => { const found = sizeOf(option.value); return found && Number(found[1]) === board.width && Number(found[2]) === board.height; })?.value ?? 'custom';
  const choose = (value) => { const found = sizeOf(value); if (found) Object.assign(board, { width: Number(found[1]), height: Number(found[2]) }); };
  const pixelWhy = board.width * board.height > 64_000_000 ? t('A whiteboard holds 64 million pixels at most.') : '';

  // the picture of what it will be: its proportions, its ground and its grid, small
  const previewScale = Math.min(240 / board.width, 150 / board.height);
  const ink = isDark(board.color) ? 'rgba(255,255,255,0.22)' : 'rgba(0,0,0,0.18)';
  const step = Math.max(3, board.gridSize * previewScale);
  const pattern = board.grid === 'dots' ? { backgroundImage: `radial-gradient(circle, ${ink} 1px, transparent 1.4px)`, backgroundSize: `${step}px ${step}px` }
    : board.grid === 'lines' ? { backgroundImage: `linear-gradient(${ink} 1px, transparent 1px), linear-gradient(90deg, ${ink} 1px, transparent 1px)`, backgroundSize: `${step}px ${step}px` } : {};

  return (
    <FormDialog title={t('New whiteboard')} lead={t('A new picture of one color to draw on, opened as a tab with the pen in hand.')}
      actionLabel={t('Make it')} actionIcon={<DrawOutlined />} busyKey="whiteboard" isDisabled={Boolean(pixelWhy)} actionWhy={pixelWhy}
      onAction={async () => { if (await whiteboardMake()) onClose(); }} onClose={onClose}>
      <Box sx={{ display: 'flex', gap: 2.5, alignItems: 'flex-start', flexWrap: 'wrap' }}>
        <Box sx={{ flex: '1 1 260px', display: 'flex', flexDirection: 'column', gap: 1.5, minWidth: 0 }}>
          <SelectField label={t('Size')} value={chosen} onChange={choose} optionList={optionList} />
          <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
            <NumberField label={t('Width')} value={board.width} {...SIDE} step={10} onChange={(value) => { if (value !== '') board.width = value; }} sx={{ flex: 1 }} />
            <Typography color="text.secondary">x</Typography>
            <NumberField label={t('Height')} value={board.height} {...SIDE} step={10} onChange={(value) => { if (value !== '') board.height = value; }} sx={{ flex: 1 }} />
          </Box>
          <Box>
            <Typography variant="body2" color="text.secondary" sx={{ mb: 0.75 }}>{t('Ground')}</Typography>
            <ColorSwatches label={t('Ground')} colorList={GROUND_LIST} value={board.color} onChoose={(color) => { board.color = color; }} />
          </Box>
          <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.25, flexWrap: 'wrap' }}>
            <Typography variant="body2" color="text.secondary">{t('Grid')}</Typography>
            <ToggleButtonGroup size="small" exclusive value={board.grid} onChange={(event, next) => { if (next) board.grid = next; }} aria-label={t('Grid')}>
              {[['none', 'None'], ['dots', 'Dots'], ['lines', 'Lines']].map(([value, word]) => (
                <ToggleButton key={value} value={value} sx={{ px: '10px !important', height: '28px !important', textTransform: 'none' }}>{t(word)}</ToggleButton>
              ))}
            </ToggleButtonGroup>
            {board.grid !== 'none' ? <NumberField label={t('Grid spacing')} value={board.gridSize} min={8} max={400} step={4} onChange={(value) => { if (value !== '') board.gridSize = value; }} sx={{ width: 120 }} /> : null}
          </Box>
        </Box>
        <Box sx={{ flex: 'none', width: 240, display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 0.75 }}>
          <Box aria-hidden="true" sx={{ width: board.width * previewScale, height: board.height * previewScale, bgcolor: board.color, border: 1, borderColor: 'divider', boxShadow: '0 1px 4px rgba(0,0,0,0.18)', ...pattern }} />
          <Typography variant="body2" color="text.secondary" sx={{ fontVariantNumeric: 'tabular-nums' }}>{`${board.width} x ${board.height}`}</Typography>
        </Box>
      </Box>
    </FormDialog>
  );
});
