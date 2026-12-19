// Captures moved or copied to a folder (doc/scap_impl_ui.md#sent-to-a-folder): a questionnaire of the
// kit (StepDialog) of one or two steps. First where: Move or Copy (for those saved to a file), and the
// folder, found by its name through File Search or gone to through the folders (the kit's FolderPick);
// then, only when files of the same name are there, what to do with each pair (the kit's
// FileClashList): replace the file there (into the Recycle Bin), keep both (the capture under a free
// name), or skip it. File Search not running: said, with Start File Search when the app saw where it is.
import { useEffect, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Typography from '@mui/material/Typography';
import DriveFileMoveOutlined from '@mui/icons-material/DriveFileMoveOutlined';
import { FileClashList } from '@wwf971/react-comp-misc/mui/FileClashList.jsx';
import { FolderPick } from '@wwf971/react-comp-misc/mui/FolderPick.jsx';
import { StepDialog } from '@wwf971/react-comp-misc/mui/StepDialog.jsx';
import { fileUrl } from '../api.js';
import { t } from '../i18n.js';
import { captureUrl, fileSearchStart, fileSearchState, folderList, folderMake, folderPlaces, folderSearch, sendPlan, sendRun, store } from '../store.js';

const GROUP_WORD = { recent: 'Sent to lately', folder: 'Folders', drive: 'Drives' };
const PLACE_WORD = { save: 'Save folder', desktop: 'Desktop', documents: 'Documents', pictures: 'Pictures', videos: 'Videos', downloads: 'Downloads', home: 'Home folder' };
const nameOf = (path) => String(path ?? '').split(/[\\/]/).filter(Boolean).pop() ?? '';

// why File Search cannot find a folder now, in the words of the page (the core says a kind of it)
function finderWhyOf(finder) {
  const why = finder.whyKind === 'notRunning' ? t('File Search is not running, or does not let programs search (its Settings › General › Other programs).')
    : finder.whyKind === 'noAnswer' ? t('File Search does not answer: it may have ended without saying so. Start it again.')
      : finder.whyKind === 'unreadable' ? t("File Search's discovery file could not be read.") : finder.why;
  // never seen running: it cannot be started from here yet
  return finder.isStartable ? why : `${why} ${t('Start it once yourself: from then on it can be started from here.')}`;
}

export const SendDialog = observer(function SendDialog({ idList, onClose }) {
  const captureList = idList.map((id) => store.session.tabList.find((tab) => tab.id === id)).filter(Boolean);
  const [mode, modeSet] = useState('move');
  const [folder, folderSet] = useState('');
  const [plan, planSet] = useState(null);
  const [planProblem, planProblemSet] = useState('');
  const [choiceById, choiceByIdSet] = useState({});
  const [finder, finderSet] = useState({ isFound: true, why: '', isStartable: false });
  const [placeList, placeListSet] = useState([]);

  const finderRead = () => fileSearchState().then(finderSet).catch((error) => finderSet({ isFound: false, why: error.message, isStartable: false }));
  useEffect(() => {
    finderRead();
    folderPlaces().then((answer) => placeListSet(answer.placeList ?? [])).catch(() => {});
  }, []);

  // what sending there would do, read again when the folder or the mode changes
  useEffect(() => {
    if (!folder) { planSet(null); return undefined; }
    let isGone = false;
    sendPlan(idList, folder, mode)
      .then((answer) => {
        if (isGone) return;
        planSet(answer);
        planProblemSet('');
        // a file of the same name: both kept unless a person says otherwise (nothing lost, nothing left out)
        choiceByIdSet((now) => Object.fromEntries(answer.itemList.filter((item) => item.clash).map((item) => [item.id, now[item.id] ?? 'both'])));
      })
      .catch((error) => { if (!isGone) { planSet(null); planProblemSet(error.message); } });
    return () => { isGone = true; };
  }, [folder, mode]);

  const isAnySaved = captureList.some((capture) => capture.saved?.path && capture.isFileFound !== false);
  const sendableList = plan ? plan.itemList.filter((item) => !item.problem) : [];
  const problemList = plan ? plan.itemList.filter((item) => item.problem) : [];
  const clashList = sendableList.filter((item) => item.clash);
  const isAllSave = sendableList.length > 0 && sendableList.every((item) => item.action === 'save');
  const finishLabel = t('Send');
  const what = captureList.length === 1 ? captureList[0].name : t('{count} captures', { count: captureList.length });
  const stepWhy = !folder ? t('Choose a folder: find it by its name, or go into one.')
    : planProblem ? planProblem
      : !plan ? t('Reading the folder…')
        : !sendableList.length ? t('Nothing can be sent there: {why}', { why: problemList[0]?.problem ?? '' }) : '';

  const pairList = clashList.map((item) => {
    const capture = captureList.find((one) => one.id === item.id);
    const isPicture = capture?.kind === 'image';
    const state = item.action === 'save' ? t('Not saved yet') : item.isChanged ? t('Changed since it was saved') : '';
    return {
      id: item.id,
      coming: { name: item.fileName, size: item.coming.size, timeMs: item.coming.mtimeMs, detail: [`${item.coming.width} x ${item.coming.height}`, state].filter(Boolean).join(' · '), preview: isPicture ? captureUrl(capture) : null },
      there: { name: nameOf(item.clash.path), size: item.clash.size, timeMs: item.clash.mtimeMs, detail: item.clash.width ? `${item.clash.width} x ${item.clash.height}` : '', preview: item.clash.preview ? fileUrl(item.clash.preview) : null },
      bothName: nameOf(item.bothPath),
    };
  });

  const stepList = [
    {
      id: 'where', label: t('Where'),
      title: t('Where should {what} be sent?', { what }),
      lead: finder.isFound ? t('Type a name to find a folder through File Search, or go into one from the places below.') : t('Go into a folder from the places below.'),
      isReady: !stepWhy, why: stepWhy,
      body: (
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1.25, flex: '1 1 auto', minHeight: 0 }}>
          {isAnySaved ? (
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.25, flexWrap: 'wrap' }}>
              <ToggleButtonGroup size="small" exclusive value={mode} onChange={(event, next) => { if (next) modeSet(next); }} aria-label={t('How it is sent')}>
                <ToggleButton value="move" sx={{ px: '12px !important', height: '28px !important', textTransform: 'none' }}>{t('Move')}</ToggleButton>
                <ToggleButton value="copy" sx={{ px: '12px !important', height: '28px !important', textTransform: 'none' }}>{t('Copy')}</ToggleButton>
              </ToggleButtonGroup>
              <Typography variant="body2" color="text.secondary">
                {mode === 'move' ? t('Its file goes to the folder, and the tab follows it.') : t('A copy of its file is put there; the tab stays with its own file.')}
              </Typography>
            </Box>
          ) : null}
          {captureList.some((capture) => !capture.saved?.path || capture.isFileFound === false) ? (
            <Typography variant="body2" color="text.secondary">{t('A picture not saved yet is saved into the folder, and its tab is bound to it.')}</Typography>
          ) : null}
          <FolderPick value={folder} onChange={folderSet} searchRun={folderSearch} listRun={folderList} makeRun={folderMake} placeList={placeList}
            groupLabelOf={(group) => t(GROUP_WORD[group] ?? group)} placeLabelOf={(place) => (place.label ? t(PLACE_WORD[place.label] ?? place.label) : place.group === 'recent' ? nameOf(place.path) : '')}
            searchWhy={finder.isFound ? '' : finderWhyOf(finder)}
            searchAction={!finder.isFound && finder.isStartable ? { label: t('Start File Search'), act: () => fileSearchStart().then((state) => { if (state) finderSet(state); else finderRead(); }) } : undefined}
            placeholder={t('A folder by its name (File Search)')} />
          {problemList.length && sendableList.length ? (
            <Typography variant="body2" color="warning.main">{t('{count} cannot be sent there: {why}', { count: problemList.length, why: problemList.map((item) => `${item.name} (${item.problem})`).join(', ') })}</Typography>
          ) : null}
        </Box>
      ),
    },
    ...(clashList.length ? [{
      id: 'same', label: t('Same names'),
      title: clashList.length === 1 ? t('A file of the same name is there') : t('{count} files of the same name are there', { count: clashList.length }),
      lead: t('Choose for each: replace the file there, keep both, or skip.'),
      isReady: true,
      body: <FileClashList pairList={pairList} value={choiceById} onChange={choiceByIdSet}
        choiceTitleOf={(choice) => (choice === 'replace' ? t('The file there goes to the Recycle Bin.') : choice === 'both' ? t('The capture is put beside it under a free name (_2).') : t('This capture is not sent.'))} />,
    }] : []),
  ];

  return (
    <StepDialog title={captureList.length === 1 ? t('Send to a folder') : t('Send {count} captures to a folder', { count: captureList.length })}
      stepList={stepList} finishLabel={finishLabel} finishIcon={<DriveFileMoveOutlined />} busyKey="send"
      onFinish={async () => { if (await sendRun(plan, choiceById)) onClose(); }} onClose={onClose} />
  );
});
