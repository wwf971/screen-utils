// The captures open as a table (doc/scap_impl_ui.md#the-table-of-captures; View › Captures as a table):
// a row a tab, in the order of the tabs, selected as a file manager selects (a click, Ctrl, Shift, the
// arrows, Ctrl+A: the kit's VirtualTable). What is done with the rows selected stands above them and in
// the menu of a right click: moved or copied to a folder (SendDialog), their tabs closed. A double click
// or Enter shows the capture's tab.
import { observer } from 'mobx-react-lite';
import { useState } from 'react';
import Box from '@mui/material/Box';
import Typography from '@mui/material/Typography';
import CloseOutlined from '@mui/icons-material/CloseOutlined';
import DriveFileMoveOutlined from '@mui/icons-material/DriveFileMoveOutlined';
import ImageOutlined from '@mui/icons-material/ImageOutlined';
import OpenInBrowserOutlined from '@mui/icons-material/OpenInBrowserOutlined';
import VideocamOutlined from '@mui/icons-material/VideocamOutlined';
import { ActionButton } from '@wwf971/react-comp-misc/mui';
import { PointMenu } from '@wwf971/react-comp-misc/mui/MenuBar.jsx';
import { VirtualTable } from '@wwf971/react-comp-misc/mui/VirtualTable.jsx';
import { selectionEmpty } from '@wwf971/react-comp-misc/mui/virtual-table-data.js';
import { t } from '../i18n.js';
import { sendAsk, sendIdList, store, tabActivate, tabClose } from '../store.js';
import { timeShow } from './App.jsx';

const CUT = { overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', minWidth: 0 };

// where a capture is kept, as a person reads it
function fileOf(capture) {
  if (capture.saved?.path) return capture.isFileFound === false ? `${capture.saved.path} (${t('no longer there')})` : capture.saved.path;
  if (capture.deleted?.path) return t('File deleted: {path}', { path: capture.deleted.path });
  return t('Not saved');
}

const COLUMN_LIST = [
  { id: 'name', label: 'Name', width: 260, render: (capture) => (
    <>
      {capture.kind === 'record' ? <VideocamOutlined sx={{ fontSize: 17, color: '#e7000b', flex: 'none' }} /> : <ImageOutlined sx={{ fontSize: 17, color: '#2b7fff', flex: 'none' }} />}
      <Box component="span" sx={CUT}>{capture.name}</Box>
      {capture.isDirty ? <Box component="span" title={t('It holds something no file holds')} sx={{ color: 'error.main', fontSize: 11, flex: 'none' }}>◆</Box> : null}
    </>
  ) },
  { id: 'kind', label: 'Kind', width: 96, render: (capture) => (capture.kind === 'record' ? t('Recording') : capture.mode === 'whiteboard' ? t('Whiteboard') : t('Picture')) },
  { id: 'size', label: 'Size', width: 110, align: 'right', render: (capture) => `${capture.width} x ${capture.height}` },
  { id: 'time', label: 'Taken at', width: 180, render: (capture) => <Box component="span" sx={CUT}>{timeShow(capture.time)}</Box> },
  { id: 'file', label: 'File', width: 420, render: (capture) => <Box component="span" title={fileOf(capture)} sx={{ ...CUT, color: capture.saved?.path && capture.isFileFound !== false ? 'text.secondary' : 'text.disabled' }}>{fileOf(capture)}</Box> },
];

export const CaptureTable = observer(function CaptureTable() {
  const [menuAt, menuAtSet] = useState(null);
  const tabList = store.session.tabList;
  const idList = sendIdList();
  const noneWhy = idList.length ? '' : t('Select captures in the table first.');
  // the tab of a row shown, the table put away
  const show = (at) => {
    const capture = tabList[at];
    if (!capture) return;
    store.isTableShown = false;
    tabActivate(capture.id);
  };
  const closeSelected = async () => {
    store.tableSelection = selectionEmpty();
    for (const id of idList) await tabClose(id);
  };
  const itemList = [
    { id: 'send', label: t('Send to a folder…'), Icon: DriveFileMoveOutlined, isDisabled: Boolean(noneWhy), disabledWhy: noneWhy, act: () => sendAsk(idList) },
    { id: 'show', label: t('Show the tab'), Icon: OpenInBrowserOutlined, isDisabled: idList.length !== 1, disabledWhy: t('Select one capture.'), act: () => show(store.tableSelection.focus) },
    { kind: 'divider' },
    { id: 'close', label: t('Close the tabs'), Icon: CloseOutlined, isDisabled: Boolean(noneWhy), disabledWhy: noneWhy, act: closeSelected },
  ];
  return (
    <Box sx={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', bgcolor: 'background.paper' }}>
      <Box sx={{ flex: 'none', display: 'flex', alignItems: 'center', gap: 1, px: 1, py: 0.75, borderBottom: 1, borderColor: 'divider' }}>
        <Typography variant="body2" color="text.secondary" sx={{ mr: 'auto' }}>
          {t('{count} of {total} selected', { count: idList.length, total: tabList.length })}
        </Typography>
        <ActionButton size="small" variant="contained" disableElevation icon={<DriveFileMoveOutlined />} disabled={Boolean(noneWhy)} disabledWhy={noneWhy} onClick={() => sendAsk(idList)}>{t('Send to a folder…')}</ActionButton>
        <ActionButton size="small" variant="outlined" icon={<CloseOutlined />} disabled={Boolean(noneWhy)} disabledWhy={noneWhy} onClick={closeSelected}>{t('Close the tabs')}</ActionButton>
      </Box>
      <VirtualTable tableId="captures" label={t('Captures')}
        columnList={COLUMN_LIST.map((column) => ({ ...column, label: t(column.label) }))}
        rowCount={tabList.length} rowAt={(at) => tabList[at]} onRangeNeed={() => {}}
        rowVersion={tabList.map((tab) => `${tab.id}:${tab.name}:${tab.isDirty}:${tab.saved?.path ?? ''}:${tab.isFileFound}:${tab.width}x${tab.height}`).join('|')}
        selection={store.tableSelection} onSelectionChange={(next) => { store.tableSelection = next; }}
        onOpen={(at) => show(at)}
        onRowContextMenu={(at, point) => menuAtSet(point)}
        isDimmedOf={(capture) => capture.kind === 'record' && capture.isFileFound === false}
        empty={t('No capture is open.')} />
      <PointMenu at={menuAt} itemList={itemList} onClose={() => menuAtSet(null)} label={t('Captures')} />
    </Box>
  );
});
