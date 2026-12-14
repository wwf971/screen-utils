// The trash (doc/scap_core.md#release-and-the-trash): the captures released while no file held them,
// the newest first, each with its picture, when it was taken and released, and how long it still waits
// (trash.keepDays) before it is removed for good. Restored, a capture is a tab again; deleted, it is gone.
// The trashbin is emptied at once, after a question.
import { useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Typography from '@mui/material/Typography';
import DeleteForeverOutlined from '@mui/icons-material/DeleteForeverOutlined';
import RestoreFromTrashOutlined from '@mui/icons-material/RestoreFromTrashOutlined';
import VideocamOutlined from '@mui/icons-material/VideocamOutlined';
import { ActionButton, DataTable, DetailDialog, FormDialog } from '@wwf971/react-comp-misc/mui';
import { fileUrl } from '../api.js';
import { t } from '../i18n.js';
import { store, trashClear, trashDelete, trashRestore } from '../store.js';
import { timeShow } from './App.jsx';

const DAY_MS = 86_400_000;

// how many days a capture released at a time still waits, with the days the trash keeps one
function daysLeftOf(time, keepDays) {
  const released = Date.parse(time);
  if (Number.isNaN(released)) return keepDays;
  return Math.max(0, Math.ceil((released + keepDays * DAY_MS - Date.now()) / DAY_MS));
}

export const TrashDialog = observer(function TrashDialog({ onClose }) {
  const [isAsking, isAskingSet] = useState(false);
  const trashList = store.session.trashList ?? [];
  const keepDays = store.valueOf('trash.keepDays') ?? 30;
  const columnList = [
    {
      key: 'picture', title: 'Picture', widthMin: 96, isNoWrap: true,
      render: (row) => (row.kind === 'image'
        ? <Box component="img" src={fileUrl(`capture/${row.id}/${row.imageVersion}`)} alt={row.name} sx={{ display: 'block', width: 80, height: 48, objectFit: 'contain', bgcolor: 'action.hover', borderRadius: '3px' }} />
        : <VideocamOutlined sx={{ color: 'text.secondary' }} />),
    },
    { key: 'name', title: 'Name', render: (row) => row.name, widthSample: '20261212_02252200+09' },
    { key: 'size', title: 'Size', render: (row) => `${row.width} x ${row.height}`, widthSample: '2560 x 1440' },
    { key: 'time', title: 'Released', render: (row) => timeShow(row.time), widthSample: '2026-12-12 02:25:22 +09' },
    { key: 'left', title: 'Removed in', render: (row) => t('{count} days', { count: daysLeftOf(row.time, keepDays) }), widthSample: '30 days' },
    {
      key: 'action', title: '', widthMin: 220, isNoWrap: true,
      render: (row) => (
        <Box sx={{ display: 'flex', gap: 0.5 }}>
          <ActionButton variant="text" icon={<RestoreFromTrashOutlined />} busyKey="trash" onClick={() => trashRestore(row.id)}>{t('Restore')}</ActionButton>
          <ActionButton variant="text" color="error" icon={<DeleteForeverOutlined />} busyKey="trash" onClick={() => trashDelete(row.id)}>{t('Delete for good')}</ActionButton>
        </Box>
      ),
    },
  ];
  return (
    <>
      <DetailDialog title={t('Trashbin')} width="lg" onClose={onClose}
        headerActions={(
          <ActionButton variant="text" color="error" icon={<DeleteForeverOutlined />} disabled={!trashList.length} disabledWhy={t('The trashbin is empty.')} onClick={() => isAskingSet(true)}>{t('Empty the trashbin')}</ActionButton>
        )}>
        <Typography variant="body2" color="text.secondary" sx={{ flex: 'none' }}>
          {t('A capture released while no file holds it waits here {days} days, then is removed for good (Settings, General). Restored, it is a tab again.', { days: keepDays })}
        </Typography>
        <Box sx={{ flex: 1, minHeight: 0, overflowY: 'auto', overscrollBehaviorY: 'contain' }}>
          {trashList.length
            ? <DataTable tableId="trash" columnList={columnList} rowList={trashList} rowKey={(row) => row.id} />
            : <Typography variant="body2" color="text.secondary" sx={{ py: 2 }}>{t('The trashbin is empty.')}</Typography>}
        </Box>
      </DetailDialog>
      {isAsking ? (
        <FormDialog title={t('Empty the trashbin?')} lead={t('{count} captures are removed for good: they cannot be restored.', { count: trashList.length })}
          actionLabel={t('Delete for good')} actionColor="error" busyKey="trash" onClose={() => isAskingSet(false)}
          onAction={async () => { if (await trashClear()) isAskingSet(false); }} />
      ) : null}
    </>
  );
});
