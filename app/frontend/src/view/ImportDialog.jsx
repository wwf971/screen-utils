// A file of settings taken (doc/scap_impl_ui.md#a-file-of-the-settings): what it would change is shown
// before anything changes, entry by entry (config/import/read), with how it is taken:
//
//   Restore   the file's settings and keys; what it does not set goes back to its default (a backup put back)
//   Merge     only what the file sets; the rest stays as it is
//
// What this version does not take (a setting or a command it does not know, a value or a key it
// refuses) is listed, with why, and left out: the rest is taken all the same.
import { useState } from 'react';
import { observer } from 'mobx-react-lite';
import Alert from '@mui/material/Alert';
import Box from '@mui/material/Box';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Typography from '@mui/material/Typography';
import { DataTable, DetailDialog, ImportIcon, StatusChip } from '@wwf971/react-comp-misc/mui';
import { t } from '../i18n.js';
import { settingsImport } from '../store.js';
import { valueWordOf } from '../value-word.js';
import { timeShow } from './App.jsx';

const MODE_LIST = [['replace', 'Restore'], ['merge', 'Merge']];

// why an entry is left out, in the words of the language shown; the core's own words under the pointer
function whyLeftOf(entry) {
  if (entry.status === 'unknown') return entry.kind === 'setting' ? t('This version has no such setting.') : t('This version has no such command.');
  return entry.kind === 'setting' ? t('This setting does not take this value.') : t('This key cannot be bound so.');
}

// what the core noted of the file, in the words of the language shown
function noteText(note) {
  if (note.kind === 'later') return t('A later version of the app wrote this file (shape {from}; this version reads {to}): what this version knows is taken.', note);
  if (note.kind === 'lifted') return t('The file was written by an earlier version: it was read as this version reads it.');
  return note.message ?? String(note);
}

// what a key runs, as a person reads it: its command, or nothing
const runText = (title) => (title ? t(title) : t('Nothing'));

export const ImportDialog = observer(function ImportDialog({ plan, onClose }) {
  const [mode, modeSet] = useState('replace');
  const entryList = plan.entryList ?? [];
  const shownList = entryList.filter((entry) => entry.status !== 'same' && (mode === 'replace' || !entry.isReplaceOnly));
  const takenCount = shownList.filter((entry) => entry.status === 'change' || entry.status === 'reset').length;
  const sameCount = entryList.filter((entry) => entry.status === 'same').length;
  const columnList = [
    { key: 'what', title: 'What', render: (entry) => (entry.kind === 'setting' ? (entry.status === 'unknown' ? entry.key : t(entry.label)) : t('Key {key}', { key: entry.key || '?' })), widthSample: 'Ask where to save each time' },
    { key: 'now', title: 'Now', render: (entry) => (entry.kind === 'setting' ? valueWordOf(entry.key, entry.now) : runText(entry.now)), widthSample: 'Capture a rectangle' },
    { key: 'file', title: 'After', render: (entry) => (entry.kind === 'setting' ? valueWordOf(entry.key, entry.file) : entry.status === 'unknown' ? entry.file : runText(entry.file)), widthSample: 'Capture a rectangle' },
    {
      key: 'status', title: 'Change', widthMin: 150,
      render: (entry) => (
        <Box sx={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-start', gap: '2px', py: '2px' }}>
          {entry.status === 'change' ? <StatusChip status="done" label={t('Taken')} />
            : entry.status === 'reset' ? <StatusChip status="warning" label={t('Back to the default')} />
              : <StatusChip status="error" label={t('Left out')} />}
          {entry.status === 'unknown' || entry.status === 'invalid'
            ? <Typography variant="caption" color="text.secondary" title={entry.message || undefined} sx={{ lineHeight: 1.3 }}>{whyLeftOf(entry)}</Typography> : null}
        </Box>
      ),
    },
  ];
  const take = async () => {
    if (await settingsImport(plan.path, mode)) onClose();
  };
  return (
    <DetailDialog title={t('Import settings')} width="md" onClose={onClose} actionLabel={t('Import')} actionIcon={<ImportIcon />} busyKey="settingsFile" onAction={take}
      isDisabled={!takenCount} actionWhy={t('Nothing would change: the file sets what is set already.')}>
      <Box sx={{ flex: 'none', display: 'flex', flexDirection: 'column', gap: 1 }}>
        <Typography variant="body2" sx={{ overflowWrap: 'anywhere' }}>{plan.path}</Typography>
        <Typography variant="caption" color="text.secondary">
          {t('Written by {app} {version} at {time}', { app: plan.app?.name ?? '?', version: plan.app?.version ?? '', time: timeShow(plan.time) || '?' })}
        </Typography>
        {(plan.noteList ?? []).map((note, index) => <Alert key={index} severity="info" variant="outlined" sx={{ py: 0 }}>{noteText(note)}</Alert>)}
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5, flexWrap: 'wrap' }}>
          <ToggleButtonGroup size="small" exclusive value={mode} onChange={(event, next) => { if (next) modeSet(next); }} aria-label={t('How the file is taken')}>
            {MODE_LIST.map(([id, word]) => <ToggleButton key={id} value={id} sx={{ height: '28px !important', px: '10px !important' }}>{t(word)}</ToggleButton>)}
          </ToggleButtonGroup>
          <Typography variant="body2" color="text.secondary" sx={{ flex: 1, minWidth: 240 }}>
            {mode === 'replace'
              ? t('The settings and keys become those of the file: what it does not set goes back to its default.')
              : t('Only what the file sets is taken: the rest stays as it is.')}
          </Typography>
        </Box>
      </Box>
      <Box sx={{ flex: 1, minHeight: 0, overflowY: 'auto', overscrollBehaviorY: 'contain' }}>
        {shownList.length
          ? <DataTable tableId="settings-import" columnList={columnList} rowList={shownList} rowKey={(entry) => entry.id} />
          : <Typography variant="body2" color="text.secondary" sx={{ py: 2 }}>{t('Nothing would change: the file sets what is set already.')}</Typography>}
        {sameCount ? <Typography variant="caption" color="text.secondary" component="div" sx={{ mt: 1 }}>{t('{count} already as in the file.', { count: sameCount })}</Typography> : null}
      </Box>
    </DetailDialog>
  );
});
