// The size of an image changed (doc/scap_impl_ui.md#resize): its width and its height in pixels, kept
// in proportion unless a person says otherwise, or a percentage of what it is.
import { useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Checkbox from '@mui/material/Checkbox';
import FormControlLabel from '@mui/material/FormControlLabel';
import Typography from '@mui/material/Typography';
import { FormDialog } from '@wwf971/react-comp-misc/mui';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { t } from '../i18n.js';
import { resize } from '../store.js';

export const ResizeDialog = observer(function ResizeDialog({ capture, onClose }) {
  const [width, widthSet] = useState(capture.width);
  const [height, heightSet] = useState(capture.height);
  const [isRatioKept, isRatioKeptSet] = useState(true);
  const ratio = capture.width / capture.height;
  const widthChange = (value) => {
    if (value === '') return;
    widthSet(value);
    if (isRatioKept) heightSet(Math.max(1, Math.round(value / ratio)));
  };
  const heightChange = (value) => {
    if (value === '') return;
    heightSet(value);
    if (isRatioKept) widthSet(Math.max(1, Math.round(value * ratio)));
  };
  const percent = Math.round((width / capture.width) * 1000) / 10;
  const isSame = width === capture.width && height === capture.height;
  return (
    <FormDialog title={t('Resize')} width="xs" actionLabel={t('Resize')} busyKey="image" isDisabled={isSame} actionWhy={t('The size is the one it has.')} onClose={onClose}
      onAction={async () => { await resize(width, height); onClose(); }}
      lead={t('Now {width} x {height} pixels.', { width: capture.width, height: capture.height })}>
      <Box sx={{ display: 'grid', gridTemplateColumns: 'auto 1fr', alignItems: 'center', columnGap: 2, rowGap: 1.25 }}>
        <Typography variant="body2">{t('Width')}</Typography>
        <NumberField ariaLabel={t('Width')} value={width} min={1} max={30000} onChange={widthChange} />
        <Typography variant="body2">{t('Height')}</Typography>
        <NumberField ariaLabel={t('Height')} value={height} min={1} max={30000} onChange={heightChange} />
        <Typography variant="body2">{t('Percent')}</Typography>
        <NumberField ariaLabel={t('Percent')} value={percent} min={1} max={1000} onChange={(value) => { if (value !== '') { widthSet(Math.max(1, Math.round((capture.width * value) / 100))); heightSet(Math.max(1, Math.round((capture.height * value) / 100))); } }} />
      </Box>
      <FormControlLabel control={<Checkbox size="small" checked={isRatioKept} onChange={(event) => { isRatioKeptSet(event.target.checked); if (event.target.checked) heightSet(Math.max(1, Math.round(width / ratio))); }} />} label={t('Keep the proportion')} />
    </FormDialog>
  );
});
