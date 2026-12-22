// The delay before a screenshot, typed (doc/scap_impl_ui.md#a-delay; Capture › Delay › Custom delay…): any
// number of seconds beside those the menus offer.
import { useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Typography from '@mui/material/Typography';
import { FormDialog } from '@wwf971/react-comp-misc/mui';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { t } from '../i18n.js';
import { delaySet, store } from '../store.js';

export const DelayDialog = observer(function DelayDialog({ onClose }) {
  const isOffered = store.delaySeconds === 0 || store.info?.delayList?.includes(store.delaySeconds);
  const [seconds, secondsSet] = useState(isOffered ? store.delayCustom : store.delaySeconds);
  const max = store.config.declareList?.find((declare) => declare.key === 'capture.delaySeconds')?.max ?? 3600;
  return (
    <FormDialog title={t('Delay before a screenshot')} width="xs" actionLabel={t('Set the delay')} busyKey="settings" onClose={onClose}
      onAction={async () => { store.delayCustom = seconds; await delaySet(seconds); onClose(); }}
      lead={t('Every screenshot is taken so many seconds after it is asked for. A countdown is shown meanwhile; it is not in the picture.')}>
      <Box sx={{ display: 'grid', gridTemplateColumns: 'auto 1fr', alignItems: 'center', columnGap: 2 }}>
        <Typography variant="body2">{t('Seconds')}</Typography>
        <NumberField ariaLabel={t('Seconds')} value={seconds} min={1} max={max} onChange={(value) => { if (value !== '') secondsSet(value); }} />
      </Box>
    </FormDialog>
  );
});
