// The data folder changed (doc/scap_core.md#the-data-folder), one question a step: where the data goes
// (typed with ~ and the variables of the environment, or chosen, or the default folder), what the new
// folder starts with (the current data copied there, the data it holds already, nothing), what becomes
// of the data left (kept, or deleted once the app no longer reads it), then what will be done. The app
// starts again on the new folder: the window does it (data_change).
import { useEffect, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import Button from '@mui/material/Button';
import TextField from '@mui/material/TextField';
import Typography from '@mui/material/Typography';
import { sizeText } from '@wwf971/react-comp-misc/mui';
import { ChoiceCards, StepDialog } from '@wwf971/react-comp-misc/mui/StepDialog.jsx';
import { folderPick, isWindow } from '../api.js';
import { t } from '../i18n.js';
import { dataChange, dataInspect, store } from '../store.js';

// what a folder holds, in words
function heldText(said) {
  if (!said.exists) return t('It does not exist yet: it is made.');
  if (said.hasData) return t('It holds data of the app ({count} files, {size}).', { count: said.fileCount, size: sizeText(said.size) });
  if (said.isEmpty) return t('It is empty.');
  return t('It holds other things: the app puts its folder workspace beside them and touches nothing else.');
}

export const DataDirDialog = observer(function DataDirDialog({ onClose }) {
  const info = store.info ?? {};
  const [said, saidSet] = useState(info.dataDirSaid ?? '');
  const [held, heldSet] = useState(null);
  const [message, messageSet] = useState('');
  const [start, startSet] = useState('current');
  const [old, oldSet] = useState('keep');

  useEffect(() => {
    let isLive = true;
    const timer = setTimeout(async () => {
      try {
        const got = await dataInspect(said);
        if (!isLive) return;
        heldSet(got);
        messageSet('');
        startSet((now) => (got.hasData ? 'existing' : now === 'existing' ? 'current' : now));
      } catch (error) {
        if (isLive) { heldSet(null); messageSet(error.message); }
      }
    }, 200);
    return () => { isLive = false; clearTimeout(timer); };
  }, [said]);

  const whyWhere = message || (!held ? t('Reading the folder…') : held.isCurrent ? t('The data is in this folder already.') : held.isInsideData ? t('A folder inside the data cannot hold it.') : '');
  const current = info.dataDir ?? '';
  const startList = [
    { value: 'current', label: t('The current data'), description: t('Copied there and checked, file by file.'), isDisabled: Boolean(held?.hasData), why: t('The folder holds data of the app already: use it, or choose another folder.') },
    { value: 'existing', label: t('The data already there'), description: t('The app opens what the folder holds.'), isDisabled: !held?.hasData, why: t('The folder holds no data of the app.') },
    { value: 'empty', label: t('Nothing'), description: t('The app starts empty there: no captures, the default settings.'), isDisabled: Boolean(held?.hasData), why: t('The folder holds data of the app already: use it, or choose another folder.') },
  ];
  const isLost = start !== 'current' && old === 'delete';
  const oldList = [
    { value: 'keep', label: t('Keep it'), description: t('It stays in {path}.', { path: current }) },
    { value: 'delete', label: t('Delete it'), description: isLost ? t('Its captures and settings are lost: they are not in the new folder.') : t('Removed when the app starts again; nothing else of that folder is touched.') },
  ];
  const startWord = startList.find((one) => one.value === start)?.label;

  const stepList = [
    {
      id: 'where', label: t('Where'), title: t('Where should the app keep its data?'),
      lead: t('Now: {path}', { path: current }),
      isReady: !whyWhere, why: whyWhere,
      body: (
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1.5 }}>
          <TextField value={said} onChange={(event) => saidSet(event.target.value)} placeholder={info.defaultDataDir} autoFocus spellCheck={false}
            helperText={t('~ is the home folder; %NAME%, $NAME or ${NAME} a variable of the environment. Empty: the default folder.')}
            slotProps={{ htmlInput: { 'aria-label': t('The new data folder') } }} />
          <Box sx={{ display: 'flex', gap: 1 }}>
            <Button onClick={async () => { const picked = await folderPick({ title: t('Choose a folder') }); if (picked) saidSet(picked); }}>{t('Choose a folder…')}</Button>
            <Button onClick={() => saidSet('')} disabled={!said}>{t('The default folder')}</Button>
          </Box>
          {held ? (
            <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.5 }}>
              <Typography variant="body2" sx={{ overflowWrap: 'anywhere' }}>{t('Read as: {path}', { path: held.path })}</Typography>
              <Typography variant="body2" color="text.secondary">{heldText(held)}</Typography>
            </Box>
          ) : null}
          {message ? <Typography variant="body2" color="error">{message}</Typography> : null}
        </Box>
      ),
    },
    {
      id: 'start', label: t('Starts with'), title: t('What does the new folder start with?'),
      isReady: !startList.find((one) => one.value === start)?.isDisabled, why: t('Choose what the new folder starts with.'),
      body: <ChoiceCards value={start} onChange={startSet} optionList={startList} label={t('What the new folder starts with')} />,
    },
    {
      id: 'old', label: t('The data left'), title: t('What becomes of the data in {path}?', { path: current }),
      isReady: true,
      body: <ChoiceCards value={old} onChange={oldSet} optionList={oldList} label={t('What becomes of the data left')} />,
    },
    {
      id: 'summary', label: t('Change'), title: t('The app starts again with its data in the new folder'),
      isReady: isWindow, why: t('The data folder is changed in the window of the app, not in a browser.'),
      body: (
        <Box component="ul" sx={{ m: 0, pl: 2.5, display: 'flex', flexDirection: 'column', gap: 0.75, '& li': { fontSize: 14 } }}>
          <li>{t('The data goes to: {path}', { path: held?.path ?? '' })}</li>
          <li>{t('It starts with: {what}', { what: startWord })}</li>
          <li>{old === 'delete' ? t('The data in {path} is deleted when the app starts again.', { path: current }) : t('The data in {path} is kept.', { path: current })}</li>
          {isLost ? <Typography component="li" color="error" variant="body2">{t('Its captures and settings are lost: they are not in the new folder.')}</Typography> : null}
        </Box>
      ),
    },
  ];
  return (
    <StepDialog title={t('Change the data folder')} stepList={stepList} finishLabel={t('Change and start again')} busyKey="dataDir"
      onFinish={() => dataChange(said, start, old)} onClose={onClose} />
  );
});
