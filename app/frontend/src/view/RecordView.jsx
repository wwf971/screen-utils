// A recording shown in its tab (doc/scap_impl_ui.md#a-recording): the video itself, played where it
// stands, with where its file is. A recording is its file (it was written as it was recorded): the
// tab changes nothing of it.
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Button from '@mui/material/Button';
import Typography from '@mui/material/Typography';
import FolderOpenOutlined from '@mui/icons-material/FolderOpenOutlined';
import PlayArrowOutlined from '@mui/icons-material/PlayArrowOutlined';
import { sizeText } from '@wwf971/react-comp-misc/mui';
import { fileUrl, pathOpen, pathReveal } from '../api.js';
import { t } from '../i18n.js';

export const RecordView = observer(function RecordView({ capture }) {
  const record = capture.record ?? {};
  const url = fileUrl(`record/${capture.id}`);
  const seconds = Math.round((record.timeMs ?? 0) / 100) / 10;
  return (
    <Box sx={{ flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column', bgcolor: '#c8c8c8', '@media (prefers-color-scheme: dark)': { bgcolor: '#262626' } }}>
      <Box sx={{ flex: 1, minHeight: 0, display: 'flex', alignItems: 'center', justifyContent: 'center', p: 2 }}>
        {record.format === 'gif'
          ? <img src={url} alt={capture.name} style={{ maxWidth: '100%', maxHeight: '100%', boxShadow: '0 2px 10px rgba(0,0,0,0.25)' }} />
          : <video src={url} controls style={{ maxWidth: '100%', maxHeight: '100%', background: '#000', boxShadow: '0 2px 10px rgba(0,0,0,0.25)' }} />}
      </Box>
      <Box sx={{ flex: 'none', display: 'flex', alignItems: 'center', gap: 1.5, px: 1.5, py: 1, bgcolor: 'background.paper', borderTop: 1, borderColor: 'divider', minWidth: 0 }}>
        <Typography variant="body2" sx={{ flex: 1, minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', fontVariantNumeric: 'tabular-nums' }} title={record.path}>{record.path}</Typography>
        <Typography variant="body2" color="text.secondary" noWrap sx={{ flex: 'none', fontVariantNumeric: 'tabular-nums' }}>
          {`${seconds} s · ${record.frameCount ?? 0} ${t('frames')} · ${sizeText(record.size ?? 0)}`}
        </Typography>
        <Button startIcon={<PlayArrowOutlined />} onClick={() => pathOpen(record.path)} sx={{ flex: 'none' }}>{t('Open')}</Button>
        <Button startIcon={<FolderOpenOutlined />} onClick={() => pathReveal(record.path)} sx={{ flex: 'none' }}>{t('Show in folder')}</Button>
      </Box>
    </Box>
  );
});
