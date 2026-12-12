// The settings (doc/scap_impl_ui.md#the-settings): what the app does as a person sets it, in one dialog
// of one size, a tab a subject: where and under which name a capture is saved, how a capture and a
// recording are taken, the keys, the window. Nothing is written while it is typed: what was changed
// is a draft, written once by Save (the keys of the config into the config object of the workspace,
// the keys of the keyboard into its keyboard map). Export… and Import… at its top write what was saved
// into a file and take a file back (a backup, another machine: doc/scap_core.md#the-settings-file).
import { useEffect, useMemo, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';
import Box from '@mui/material/Box';
import ButtonBase from '@mui/material/ButtonBase';
import Chip from '@mui/material/Chip';
import Switch from '@mui/material/Switch';
import Tab from '@mui/material/Tab';
import Tabs from '@mui/material/Tabs';
import TextField from '@mui/material/TextField';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
import Typography from '@mui/material/Typography';
import { ActionButton, DataTable, DetailDialog, ExportIcon, ImportIcon, SearchField, SelectField, WhyDisabled } from '@wwf971/react-comp-misc/mui';
import { FolderField } from '@wwf971/react-comp-misc/mui/FormFields.jsx';
import { HotkeyField } from '@wwf971/react-comp-misc/mui/HotkeyField.jsx';
import { NumberField } from '@wwf971/react-comp-misc/mui/NumberField.jsx';
import { call } from '../api.js';
import { keyLabel, keyListByApi, keyOfEvent, keyRowMatches, ownBindingList, tableBuild } from '../hotkey.js';
import { t } from '../i18n.js';
import { settingsExport, settingsImportRead, settingsSave, store } from '../store.js';
import { valueWordOf } from '../value-word.js';

const TAB_LIST = [['save', 'Saving'], ['capture', 'Capture'], ['record', 'Recording'], ['key', 'Keys'], ['window', 'General']];
const TOKEN_LIST = [
  ['YYYY', 'year'], ['YY', 'year, 2 digits'], ['mm', 'month'], ['dd', 'day'], ['HH', 'hour'], ['MM', 'minute'], ['SS', 'second'], ['ff', 'hundredths of a second'], ['fff', 'milliseconds'],
  ['ZZ', 'zone: +09'], ['ZZZZ', 'zone: +0900'], ['{n}', 'number of the capture'], ['{n:4}', 'number, 4 digits'], ['{w}', 'width'], ['{h}', 'height'], ['{mode}', 'region, screen, window, record'], ['[text]', 'text as it is'],
];
const OFFSET_LIST = ['-12:00', '-11:00', '-10:00', '-09:00', '-08:00', '-07:00', '-06:00', '-05:00', '-04:00', '-03:00', '-02:00', '-01:00', '+01:00', '+02:00', '+03:00', '+03:30', '+04:00', '+05:00', '+05:30', '+06:00', '+07:00', '+08:00', '+09:00', '+09:30', '+10:00', '+11:00', '+12:00', '+13:00', '+14:00'];

// a setting on one line: what it is at the left (with what it means under it), its value at the right
function Row({ label, description, children, isWide = false }) {
  return (
    <Box sx={{ display: 'flex', alignItems: isWide ? 'stretch' : 'center', flexDirection: isWide ? 'column' : 'row', gap: isWide ? 0.75 : 2, py: 1, borderBottom: 1, borderColor: 'divider', '&:last-of-type': { borderBottom: 0 } }}>
      <Box sx={{ flex: 1, minWidth: 0 }}>
        <Typography variant="body2">{label}</Typography>
        {description ? <Typography variant="caption" color="text.secondary" component="div" sx={{ mt: '2px', lineHeight: 1.35 }}>{description}</Typography> : null}
      </Box>
      <Box sx={{ flex: 'none', display: 'flex', justifyContent: isWide ? 'stretch' : 'flex-end', minWidth: 0 }}>{children}</Box>
    </Box>
  );
}

// the field of a key of the config, by its type
function ValueField({ declare, value, onChange }) {
  if (declare.type === 'boolean') return <Switch size="small" checked={Boolean(value)} onChange={(event) => onChange(event.target.checked)} slotProps={{ input: { 'aria-label': t(declare.label) } }} />;
  if (declare.type === 'enum') {
    return (
      <ToggleButtonGroup size="small" exclusive value={value} onChange={(event, next) => { if (next !== null) onChange(next); }} aria-label={t(declare.label)}>
        {declare.valueList.map((one) => (
          <ToggleButton key={one} value={one} sx={{ height: '28px !important' }}>
            {valueWordOf(declare.key, one)}
          </ToggleButton>
        ))}
      </ToggleButtonGroup>
    );
  }
  if (declare.type === 'number') return <NumberField ariaLabel={t(declare.label)} value={value} min={declare.min} max={declare.max} onChange={(next) => { if (next !== '') onChange(next); }} sx={{ width: 130 }} />;
  return <TextField value={value ?? ''} onChange={(event) => onChange(event.target.value)} fullWidth={false} sx={{ width: 260 }} slotProps={{ htmlInput: { 'aria-label': t(declare.label) } }} />;
}

// the format of the file name: typed, with what it gives now under it, its tokens marked
const NameFormatField = observer(function NameFormatField({ format, zone, ext, onChange }) {
  const [explained, explainedSet] = useState(null);
  const [message, messageSet] = useState('');
  const input = useRef(null);
  useEffect(() => {
    let isLive = true;
    const timer = setTimeout(async () => {
      try {
        const got = await call('name/explain', { format, zone });
        if (isLive) { explainedSet(got); messageSet(''); }
      } catch (error) {
        if (isLive) messageSet(error.message);
      }
    }, 120);
    return () => { isLive = false; clearTimeout(timer); };
  }, [format, zone]);
  const insert = (token) => {
    const element = input.current;
    const [from, to] = element ? [element.selectionStart ?? format.length, element.selectionEnd ?? format.length] : [format.length, format.length];
    onChange(format.slice(0, from) + token + format.slice(to));
    requestAnimationFrame(() => { element?.focus(); element?.setSelectionRange(from + token.length, from + token.length); });
  };
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1, width: '100%' }}>
      <TextField inputRef={input} value={format} onChange={(event) => onChange(event.target.value)} error={Boolean(message)} helperText={message || undefined} spellCheck={false} slotProps={{ htmlInput: { 'aria-label': t('File name format') } }} />
      <Box sx={{ display: 'flex', alignItems: 'baseline', gap: 1, minHeight: 26, flexWrap: 'wrap' }}>
        <Typography variant="caption" color="text.secondary" sx={{ flex: 'none' }}>{t('Now gives')}</Typography>
        <Box sx={{ fontSize: 14, fontVariantNumeric: 'tabular-nums', overflowWrap: 'anywhere' }} aria-live="polite">
          {(explained?.partList ?? []).map((part, index) => (
            // what was read as a token is marked: a word that should stand as it is goes in [ ]
            <Box key={index} component="span" title={part.kind === 'text' ? undefined : part.written}
              sx={part.kind === 'text' ? undefined : { bgcolor: 'action.selected', borderRadius: '3px', px: '1px', mx: '0.5px', boxShadow: (theme) => `inset 0 -1px 0 ${(theme.vars || theme).palette.info.main}` }}>{part.text}</Box>
          ))}
          <Box component="span" sx={{ color: 'text.secondary' }}>.{ext}</Box>
        </Box>
      </Box>
      <Box sx={{ display: 'flex', flexWrap: 'wrap', gap: '4px' }}>
        {TOKEN_LIST.map(([token, word]) => (
          <Chip key={token} label={token} title={t(word)} onClick={() => insert(token)} sx={{ height: 22, fontSize: 12, borderRadius: '5px', '& .MuiChip-label': { px: '6px' } }} />
        ))}
      </Box>
    </Box>
  );
});

export const SettingsDialog = observer(function SettingsDialog({ tab: tabAsked, onClose }) {
  const [tab, tabSet] = useState(TAB_LIST.some(([id]) => id === tabAsked) ? tabAsked : 'save');
  const [valueByKey, valueByKeySet] = useState({});
  const table = useMemo(() => tableBuild(store.hotkey), [store.hotkey]);
  const [wanted, wantedSet] = useState(() => keyListByApi(table));
  const [isKeyChanged, isKeyChangedSet] = useState(false);
  const [zoneList, zoneListSet] = useState([]);
  // the keys searched: by what is typed (a name or a key), or by a key pressed
  const [keySearch, keySearchSet] = useState('');
  const [keyFind, keyFindSet] = useState('');
  useEffect(() => { call('zone/list').then((got) => zoneListSet(got.zoneList)).catch(() => {}); }, []);

  const declareList = store.config.declareList ?? [];
  const valueOf = (key) => (key in valueByKey ? valueByKey[key] : store.config.value?.[key]);
  const valueSet = (key, value) => valueByKeySet((draft) => {
    const next = { ...draft, [key]: value };
    if (value === store.config.value?.[key]) delete next[key];
    return next;
  });
  const { isMac } = store.hotkey;
  const label = (key) => keyLabel(key, isMac);

  // a key bound to two commands: both rows say so, and nothing is saved
  const clashByKey = {};
  for (const [api, keyList] of Object.entries(wanted)) for (const one of keyList) if (one.key) (clashByKey[one.key] ??= []).push(api);
  const titleOf = (api) => t(store.hotkey.commandList.find((command) => command.api === api)?.title ?? api);
  const messageOf = (api, key) => {
    if (!key) return '';
    const other = (clashByKey[key] ?? []).filter((one) => one !== api);
    if (other.length) return t('Also the key of: {command}', { command: other.map(titleOf).join(', ') });
    const told = store.globalList.find((one) => one.key === key && one.api === api);
    return told && !told.isRegistered && !isKeyChanged ? t('The system refused it: another program has this key.') : '';
  };
  const hasClash = Object.values(clashByKey).some((apiList) => apiList.length > 1);
  const keySet = (api, index, change) => {
    isKeyChangedSet(true);
    wantedSet((draft) => {
      const command = store.hotkey.commandList.find((one) => one.api === api);
      const keyList = [...(draft[api] ?? [])];
      // a command that can be a key of the whole system is one unless a person says otherwise
      keyList[index] = { key: '', isGlobal: Boolean(command?.isGlobalAllowed), ...keyList[index], ...change };
      return { ...draft, [api]: keyList.filter((one, at) => one.key || at === 0) };
    });
  };

  const isDirty = Object.keys(valueByKey).length > 0 || isKeyChanged;
  const save = async () => {
    const bindingList = isKeyChanged ? ownBindingList(store.hotkey.mapList[0], wanted, isMac) : null;
    if (await settingsSave(valueByKey, bindingList)) {
      valueByKeySet({});
      isKeyChangedSet(false);
      onClose();
    }
  };

  const zoneOptionList = useMemo(() => [
    { value: 'local', label: t('The zone of this machine') }, { value: 'UTC', label: 'UTC' },
    ...OFFSET_LIST.map((offset) => ({ value: offset, label: `UTC${offset}` })), ...zoneList.map((zone) => ({ value: zone, label: zone })),
  ], [zoneList]);

  const rowOf = (declare) => {
    const value = valueOf(declare.key);
    if (declare.key === 'save.nameFormat') {
      return (
        <Row key={declare.key} label={t(declare.label)} isWide description={t('The name a capture is saved under, read at the time it was taken. Letters that form a token are read as one: put a word that should stand as it is in [ ].')}>
          <NameFormatField format={value ?? ''} zone={valueOf('save.zone') ?? 'local'} ext={valueOf('save.format') ?? 'png'} onChange={(next) => valueSet(declare.key, next)} />
        </Row>
      );
    }
    if (declare.key === 'save.dir') {
      return (
        <Row key={declare.key} label={t(declare.label)} isWide description={t(declare.description)}>
          <Box sx={{ width: '100%' }}><FolderField value={value ?? ''} onChange={(next) => valueSet(declare.key, next)} placeholder={t('Downloads')} /></Box>
        </Row>
      );
    }
    if (declare.key === 'save.zone') {
      return (
        <Row key={declare.key} label={t(declare.label)} description={t('The zone the time of the name is written in (the token ZZ says it).')}>
          <SelectField value={value ?? 'local'} onChange={(next) => valueSet(declare.key, next)} optionList={zoneOptionList.some((option) => option.value === value) ? zoneOptionList : [{ value, label: value }, ...zoneOptionList]} isSearchable sx={{ width: 260 }} fullWidth={false} />
        </Row>
      );
    }
    if (declare.key === 'record.format') {
      const available = store.info?.recordFormatList ?? [];
      const field = <ValueField declare={{ ...declare, valueList: declare.valueList.filter((one) => available.includes(one)) }} value={available.includes(value) ? value : available[0]} onChange={(next) => valueSet(declare.key, next)} />;
      return (
        <Row key={declare.key} label={t(declare.label)} description={available.includes('mp4') ? t('mp4: H.264, small files. gif: plays anywhere, larger files, 256 colors a frame.') : t('This machine writes a gif: an mp4 is written by the encoder of Windows.')}>
          {field}
        </Row>
      );
    }
    return <Row key={declare.key} label={t(declare.label)} description={declare.description ? t(declare.description) : undefined}><ValueField declare={declare} value={value} onChange={(next) => valueSet(declare.key, next)} /></Row>;
  };

  const keyRowAllList = store.hotkey.commandList.map((command) => ({ ...command, keyList: wanted[command.api] ?? [] }));
  const keyRowList = keyRowAllList.filter((row) => {
    if (keyFind && !row.keyList.some((one) => one.key === keyFind)) return false;
    return keyRowMatches(keySearch, {
      nameList: [t(row.title), row.title, t(row.group), row.group, row.api],
      keyList: row.keyList.flatMap((one) => (one.key ? [one.key, label(one.key)] : [])),
    }, isMac);
  });
  const keyColumnList = [
    { key: 'group', title: 'Group', render: (row) => t(row.group), widthSample: 'Capture00' },
    { key: 'title', title: 'Command', render: (row) => t(row.title) },
    ...[0, 1].map((index) => ({
      key: `key${index}`, title: index === 0 ? 'Key' : 'Second key', widthMin: 200,
      render: (row) => (
        <HotkeyField aria-label={`${t(row.title)}: ${t(index === 0 ? 'Key' : 'Second key')}`} value={row.keyList[index]?.key ?? ''} keyOfEvent={keyOfEvent} labelOf={label} width={180}
          isDisabled={index === 1 && !row.keyList[0]?.key} disabledWhy={t('Give it a first key before a second one.')}
          message={messageOf(row.api, row.keyList[index]?.key)} onChange={(key) => keySet(row.api, index, { key })} />
      ),
    })),
    {
      key: 'scope', title: 'Answers', widthMin: 210, isNoWrap: true,
      render: (row) => {
        if (!row.isGlobalAllowed) return <Typography variant="body2" color="text.secondary">{t('In the editor')}</Typography>;
        const isGlobal = row.keyList.length ? row.keyList.every((one) => one.isGlobal) : true;
        const group = (
          <ToggleButtonGroup size="small" exclusive value={isGlobal ? 'global' : 'window'} disabled={!row.keyList[0]?.key} aria-label={`${t(row.title)}: ${t('Answers')}`}
            onChange={(event, next) => { if (next) { isKeyChangedSet(true); wantedSet((draft) => ({ ...draft, [row.api]: (draft[row.api] ?? []).map((one) => ({ ...one, isGlobal: next === 'global' })) })); } }}>
            <ToggleButton value="global" sx={{ height: '26px !important', px: '8px !important', whiteSpace: 'nowrap' }}>{t('Everywhere')}</ToggleButton>
            <ToggleButton value="window" sx={{ height: '26px !important', px: '8px !important', whiteSpace: 'nowrap' }}>{t('In the editor')}</ToggleButton>
          </ToggleButtonGroup>
        );
        return row.keyList[0]?.key ? group : <WhyDisabled why={t('It has no key yet.')}>{group}</WhyDisabled>;
      },
    },
  ];

  return (
    <DetailDialog title={t('Settings')} width="md" onClose={onClose} actionLabel={t('Save')} busyKey="settings" onAction={save}
      isDisabled={!isDirty || hasClash} actionWhy={hasClash ? t('A key is given to two commands.') : t('Nothing is changed.')}
      headerActions={(
        <>
          <ActionButton variant="text" icon={<ExportIcon />} busyKey="settingsFile" disabled={isDirty} disabledWhy={t('Save or drop the changes first: a file holds what is saved.')}
            onClick={settingsExport} title={t('Write the settings and keys you set into a file: a backup, or for another machine.')}>{t('Export…')}</ActionButton>
          <ActionButton variant="text" icon={<ImportIcon />} busyKey="settingsFile" disabled={isDirty} disabledWhy={t('Save or drop the changes first: a file holds what is saved.')}
            onClick={settingsImportRead} title={t('Take the settings and keys of a file: what it would change is shown first.')}>{t('Import…')}</ActionButton>
        </>
      )}>
      <Tabs value={tab} onChange={(event, next) => tabSet(next)} sx={{ flex: 'none', minHeight: 36, borderBottom: 1, borderColor: 'divider', '& .MuiTab-root': { minHeight: 36, py: 0, textTransform: 'none' } }}>
        {TAB_LIST.map(([id, word]) => <Tab key={id} value={id} label={t(word)} />)}
      </Tabs>
      <Box sx={{ flex: 1, minHeight: 0, overflowY: 'auto', overscrollBehaviorY: 'contain', pr: 0.5 }}>
        {tab === 'key' ? (
          <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
            <Typography variant="body2" color="text.secondary">
              {t('Press a field, then the key. "Everywhere" keys answer while another program has the focus. Backspace clears a key.')}
              {' '}
              <ButtonBase disableRipple onClick={() => { isKeyChangedSet(true); wantedSet(keyListByApi(tableBuild({ ...store.hotkey, mapList: store.hotkey.mapList.slice(0, 1) }))); }} sx={{ color: 'info.main', fontSize: 'inherit', verticalAlign: 'baseline' }}>{t('Back to the default keys')}</ButtonBase>
            </Typography>
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, flexWrap: 'wrap' }}>
              <SearchField value={keySearch} onChange={keySearchSet} placeholder={t('Search by name or key (Ctrl+D)')} fullWidth={false} sx={{ width: 300 }} />
              <Typography variant="body2" color="text.secondary">{t('or press the key:')}</Typography>
              <HotkeyField aria-label={t('Find a command by pressing its key')} value={keyFind} keyOfEvent={keyOfEvent} labelOf={label} width={170} onChange={keyFindSet} />
              <Typography variant="body2" color="text.secondary" sx={{ ml: 'auto', fontVariantNumeric: 'tabular-nums' }}>{t('{count} of {total}', { count: keyRowList.length, total: keyRowAllList.length })}</Typography>
            </Box>
            {keyRowList.length
              ? <DataTable tableId="settings-key" columnList={keyColumnList} rowList={keyRowList} rowKey={(row) => row.api} />
              : <Typography variant="body2" color="text.secondary" sx={{ py: 2 }}>{keyFind ? t('No command has the key {key}.', { key: label(keyFind) }) : t('No command matches.')}</Typography>}
            <Typography variant="caption" color="text.secondary" sx={{ overflowWrap: 'anywhere' }}>{t('Kept in the keyboard map of the workspace: {file}', { file: store.hotkey.file })}</Typography>
          </Box>
        ) : (
          <Box>
            {declareList.filter((declare) => declare.group === tab || (tab === 'window' && (declare.group === 'tab' || declare.group === 'edit'))).map(rowOf)}
            {tab === 'window' ? (
              <Row label={t('Where the app keeps its data')} description={store.info?.dataDirProblem || t('The captures open, the closed tabs, the trash and these settings: frontend objects of a react-doc doc page.')}>
                <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, minWidth: 0 }}>
                  <Box sx={{ minWidth: 0, textAlign: 'right' }}>
                    <Typography variant="body2" sx={{ maxWidth: 360, overflowWrap: 'anywhere' }}>{store.info?.dataDir}</Typography>
                    {store.info?.dataDirSaid && store.info.dataDirSaid !== store.info.dataDir ? <Typography variant="caption" color="text.secondary">{store.info.dataDirSaid}</Typography> : null}
                  </Box>
                  <ActionButton variant="outlined" disabled={Boolean(store.info?.isDataDirFixed) || isDirty}
                    disabledWhy={store.info?.isDataDirFixed ? t('SCAP_DATA_DIR names the data folder of this copy: it is not changed here.') : t('Save or drop the changes first: a file holds what is saved.')}
                    onClick={() => { store.dialog = { kind: 'dataDir' }; }}>{t('Change…')}</ActionButton>
                </Box>
              </Row>
            ) : null}
          </Box>
        )}
      </Box>
    </DetailDialog>
  );
});
