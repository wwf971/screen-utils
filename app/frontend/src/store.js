// What the editor holds while it is open (doc/scap_impl_ui.md#the-store): the session as the core keeps
// it (the tabs, the closed tabs), the config, the keys, and what is of the page alone: the tool in
// hand, the zoom of each tab, the rectangle selected, the shapes selected, what can be undone.
//
// The core is the truth of the tabs: every change of them is an api, whose answer is the session after
// it. What is drawn over an image changes here at once and is written after, in the order it happened.
import { observable, toJS } from 'mobx';
import { ApiError, call, callBytes, clipboardTextGet, clipboardTextSet, fileUrl, isWindow, pathReveal, savePick, filePick, windowInvoke } from './api.js';
import { clipPlace, clipRead, clipText } from './draw/clip.js';
import { rectNormal, shapeIdNew, shapeListSvg, shapeMove, shapeScale } from './draw/shape.js';
import { clockText } from '@wwf971/react-comp-misc/mui/timeline-data.js';
import { languageSet, t } from './i18n.js';

export const ZOOM_LIST = [0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 1, 1.25, 1.5, 2, 3, 4, 6, 8];
export const COLOR_LIST = ['#e7000b', '#e17100', '#f5c400', '#00a63e', '#2b7fff', '#7c3aed', '#0a0a0a', '#ffffff'];

export const store = observable({
  isReady: false,
  failure: '',
  info: null,
  session: { tabList: [], activeId: '', closedList: [], number: 0 },
  config: { value: {}, declareList: [] },
  hotkey: { mapList: [], commandList: [], isMac: false },
  // the keys of the whole system as the window registered them: [{ key, api, isRegistered, message }]
  globalList: [],
  recording: null,
  busy: {},
  notice: null,
  dialog: null,
  // the page alone
  tool: 'select',
  isDrawShown: false,
  // the edit of a recording shown (its range kept, saved over the file or as a new one): a mode, as Draw is
  isVideoEditShown: false,
  // files dragged over the window (scap:drop): the editor marks where they will open
  isDropOver: false,
  // eraser: the size of the eraser (its diameter), in the pixels of the image as the widths are;
  // textStyle: how a text is drawn, outline (a white edge and a shadow) | plain
  style: { color: COLOR_LIST[0], width: 3, size: 20, eraser: 20, textStyle: 'outline' },
  // what the eraser removes: part (a line is cut where it passes) | shape (a shape it touches, whole)
  eraseMode: 'part',
  zoomById: {},
  selectionById: {},
  // the shapes selected on the image shown, by their ids (Ctrl or Shift + a press adds or takes one)
  shapeIdSelectedList: [],
  viewport: { width: 0, height: 0 },

  get active() {
    return store.session.tabList.find((tab) => tab.id === store.session.activeId) ?? null;
  },
  get activeIndex() {
    return store.session.tabList.findIndex((tab) => tab.id === store.session.activeId);
  },
  get selection() {
    return store.selectionById[store.session.activeId] ?? null;
  },
  get valueOf() {
    return (key) => store.config.value?.[key];
  },
  // the shapes selected, as they are on the image shown
  get shapeSelectedList() {
    const idList = store.shapeIdSelectedList;
    return idList.length ? (store.active?.annotationList ?? []).filter((shape) => idList.includes(shape.id)) : [];
  },
  // everyday editing (edit.mode): a press on a shape selects it whatever the tool in hand
  get isEveryday() {
    return store.config.value?.['edit.mode'] !== 'precise';
  },

  noticeSet(tone, text, action) {
    store.notice = text ? { tone, text, action, at: Date.now() } : null;
  },
});

// how many writes of what is drawn over a capture are on their way
const pendingById = {};

const history = new Map();
const stateOf = (capture) => ({ imageVersion: capture.imageVersion, annotationList: toJS(capture.annotationList ?? []), width: capture.width, height: capture.height });

function historyOf(capture) {
  if (!history.has(capture.id)) history.set(capture.id, observable({ list: [stateOf(capture)], index: 0 }));
  return history.get(capture.id);
}

export function historyCan(capture) {
  if (!capture || capture.kind !== 'image') return { undo: false, redo: false };
  const kept = historyOf(capture);
  return { undo: kept.index > 0, redo: kept.index < kept.list.length - 1 };
}

// a change kept as a step to undo; one of a run of changes of the same kind (mergeKey: a style set on the
// same shapes, a number dragged) less than 0.7 s after the one before takes that step's place, so undo goes back over
// the whole run at once
let historyMergeLast = { key: '', at: 0 };
function historyPush(capture, mergeKey = '') {
  const kept = historyOf(capture);
  const now = Date.now();
  const isMerged = mergeKey && historyMergeLast.key === `${capture.id}|${mergeKey}` && now - historyMergeLast.at < 700 && kept.index === kept.list.length - 1 && kept.index > 0;
  historyMergeLast = { key: mergeKey ? `${capture.id}|${mergeKey}` : '', at: now };
  if (isMerged) {
    kept.list[kept.index] = stateOf(capture);
    return;
  }
  kept.list.splice(kept.index + 1);
  kept.list.push(stateOf(capture));
  // what can be undone is not without end
  if (kept.list.length > 60) kept.list.shift();
  kept.index = kept.list.length - 1;
}

export function sessionSet(session) {
  if (!session) return;
  store.session = session;
  for (const tab of session.tabList) if (tab.kind === 'image') historyOf(tab);
  if (store.shapeIdSelectedList.length) {
    const kept = store.shapeIdSelectedList.filter((id) => store.active?.annotationList?.some((shape) => shape.id === id));
    if (kept.length !== store.shapeIdSelectedList.length) store.shapeIdSelectedList = kept;
  }
}

function fail(error) {
  store.noticeSet('error', error instanceof ApiError || error instanceof Error ? error.message : String(error));
}

// something done that takes a moment, its key busy meanwhile; what it refuses is said
export async function run(key, work) {
  if (store.busy[key]) return undefined;
  store.busy[key] = true;
  try {
    return await work();
  } catch (error) {
    fail(error);
    return undefined;
  } finally {
    store.busy[key] = false;
  }
}

// the writes of what is drawn, one after the other: an answer never overtakes a later change
let queue = Promise.resolve();
const queued = (work) => {
  queue = queue.then(work).catch(fail);
  return queue;
};

export async function start() {
  try {
    const [info, session, config, hotkey] = await Promise.all([call('app/info'), call('session/get'), call('config/get'), call('hotkey/get')]);
    store.info = info;
    store.config = config;
    store.hotkey = hotkey;
    languageSet(config.value?.['app.language']);
    sessionSet(session);
    store.globalList = (await windowInvoke('hotkey_global_state')) ?? [];
    store.recording = await call('record/state');
    store.isReady = true;
    globalRefusedSay();
  } catch (error) {
    store.failure = error.message;
  }
}

// a key of the whole system the system did not give the app (another program has it) is said: the
// command it is bound to does not answer outside the editor
function globalRefusedSay() {
  const refused = store.globalList.filter((one) => !one.isRegistered);
  if (!refused.length) return;
  store.noticeSet('error', t('Another program has the key {key}: it does not answer outside the editor. Close that program and start again, or choose another key.', { key: refused.map((one) => one.key).join(', ') }),
    { label: t('Keys'), act: () => { store.dialog = { kind: 'settings', tab: 'key' }; store.noticeSet(null); } });
}

export async function sessionReload() {
  const [session, recording] = await Promise.all([call('session/get'), call('record/state')]);
  // what is drawn and still on its way to the core is not taken back by what the core held before it
  if (Object.values(pendingById).some((count) => count > 0)) return;
  sessionSet(session);
  store.recording = recording;
}

async function tabCall(name, param) {
  const answer = await call(name, param);
  sessionSet(answer.session);
  return answer;
}

export const tabActivate = (id) => { if (id !== store.session.activeId) { store.session.activeId = id; store.shapeIdSelectedList = []; queued(() => tabCall('tab/activate', { id })); } };
export const tabClose = (id) => run('tab', () => tabCall('tab/close', { id }));
export const tabCloseOthers = (id) => run('tab', () => tabCall('tab/closeOthers', { id }));
export const tabCloseAll = () => run('tab', () => tabCall('tab/closeAll', {}));
export const tabRestore = (id) => run('tab', () => tabCall('tab/restore', id ? { id } : {}));
export const tabMove = (id, index) => run('tab', () => tabCall('tab/move', { id, index }));
export const tabStep = (step) => {
  const list = store.session.tabList;
  if (list.length < 2) return;
  tabActivate(list[(store.activeIndex + step + list.length) % list.length].id);
};

// ---- the image of a tab ------------------------------------------------------------------------

function imageLoad(url) {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.crossOrigin = 'anonymous';
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error(t('The image could not be read.')));
    image.src = url;
  });
}

export const captureUrl = (capture) => fileUrl(`capture/${capture.id}/${capture.imageVersion}`);

// the picture of a capture as it is seen: its image with what is drawn over it, as a PNG. rect: a part of it alone
export async function picture(capture, rect = null) {
  const image = await imageLoad(captureUrl(capture));
  const part = rect ?? { x: 0, y: 0, w: capture.width, h: capture.height };
  const canvas = document.createElement('canvas');
  canvas.width = part.w;
  canvas.height = part.h;
  const context = canvas.getContext('2d');
  context.drawImage(image, -part.x, -part.y);
  const shapeList = toJS(capture.annotationList ?? []);
  if (shapeList.length) {
    const svg = new Blob([shapeListSvg(shapeList, part.w, part.h, { x: part.x, y: part.y })], { type: 'image/svg+xml' });
    const url = URL.createObjectURL(svg);
    try {
      context.drawImage(await imageLoad(url), 0, 0);
    } finally {
      URL.revokeObjectURL(url);
    }
  }
  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error(t('The picture could not be made.')))), 'image/png'));
}

// what is drawn over the image shown, changed: at once here, then kept by the core
export function annotationSet(capture, shapeList, { mergeKey = '' } = {}) {
  capture.annotationList = shapeList;
  capture.isDirty = true;
  historyPush(capture, mergeKey);
  const annotationList = toJS(shapeList);
  const { id } = capture;
  pendingById[id] = (pendingById[id] ?? 0) + 1;
  queued(async () => {
    let answer;
    try {
      answer = await call('capture/state/set', { id, annotationList });
    } finally {
      pendingById[id] -= 1;
    }
    // a later change is on its way: what is seen stays what was drawn last, not what this answer says
    if (pendingById[id] > 0) {
      const local = store.session.tabList.find((tab) => tab.id === id);
      const got = answer.session.tabList.find((tab) => tab.id === id);
      if (local && got) {
        got.annotationList = toJS(local.annotationList);
        got.isDirty = local.isDirty;
      }
    }
    sessionSet(answer.session);
  });
}

function historyGo(step) {
  const capture = store.active;
  if (!capture || capture.kind !== 'image') return;
  const kept = historyOf(capture);
  const next = kept.list[kept.index + step];
  if (!next) return;
  kept.index += step;
  store.shapeIdSelectedList = [];
  delete store.selectionById[capture.id];
  queued(() => tabCall('capture/state/set', { id: capture.id, imageVersion: next.imageVersion, annotationList: next.annotationList }));
}
export const undo = () => historyGo(-1);
export const redo = () => historyGo(1);

async function imageChange(name, param) {
  const capture = store.active;
  await tabCall(name, { id: capture.id, ...param });
  const changed = store.session.tabList.find((tab) => tab.id === capture.id);
  if (changed) historyPush(changed);
  delete store.selectionById[capture.id];
  store.shapeIdSelectedList = [];
}

export const crop = () => run('image', async () => {
  const capture = store.active;
  const selection = store.selection;
  if (!capture || !selection) return;
  const rect = rectNormal(selection);
  await imageChange('capture/crop', {
    rect: { x: rect.x, y: rect.y, width: rect.w, height: rect.h },
    annotationList: toJS(capture.annotationList ?? []).map((shape) => shapeMove(shape, -rect.x, -rect.y)),
  });
});

export const resize = (width, height) => run('image', async () => {
  const capture = store.active;
  if (!capture) return;
  await imageChange('capture/resize', { width, height, annotationList: toJS(capture.annotationList ?? []).map((shape) => shapeScale(shape, width / capture.width, height / capture.height)) });
});

// ---- files -------------------------------------------------------------------------------------

const IMAGE_FILTER = () => [{ name: t('Images'), extensions: ['png', 'jpg', 'jpeg', 'bmp'] }];

const OPEN_EXTENSION_LIST = ['png', 'jpg', 'jpeg', 'bmp'];
const fileNameOf = (path) => String(path).split(/[\\/]/).pop();

// A file opened as a tab (File › Open, a file dropped on the window), by the core (capture/open): a
// file a tab holds shows that tab; what is no picture the app opens, or is broken, makes no tab. Answers
// what to say of it: [tone, text], or null
async function fileOpenOne(path) {
  const name = fileNameOf(path);
  const ext = name.includes('.') ? name.split('.').pop().toLowerCase() : '';
  if (!OPEN_EXTENSION_LIST.includes(ext)) throw new Error(t('{name} is not a picture this app opens: PNG, JPEG or BMP.', { name }));
  let answer;
  try {
    answer = await call('capture/open', { path });
  } catch (error) {
    throw new Error(t('{name} could not be opened: {message}', { name, message: error.message }));
  }
  sessionSet(answer.session);
  store.shapeIdSelectedList = [];
  if (answer.found === 'tab') return ['info', t('{name} is open already: its tab is shown.', { name })];
  if (answer.found === 'closed') return ['info', t('{name} was a closed tab: it is reopened.', { name })];
  if (answer.isEditRestored) return ['success', t('{name} keeps its drawing: its shapes can be edited again.', { name })];
  if (answer.editWhyNot === 'changed') return ['info', t('{name} was changed by another program after its drawing was kept: it is opened as a plain picture.', { name })];
  if (answer.editWhyNot) return ['info', t('The drawing kept in {name} could not be read: it is opened as a plain picture.', { name })];
  return null;
}

export const fileOpen = () => run('file', async () => {
  const path = await filePick({ title: t('Open an image'), name: t('Images'), extensionList: OPEN_EXTENSION_LIST });
  if (!path) return;
  const said = await fileOpenOne(path);
  if (said) store.noticeSet(...said);
});

// files dropped on the window, each opened as File › Open opens one; what could not be opened is said,
// and makes no tab
export const filesOpen = (pathList) => run('file', async () => {
  const failList = [];
  let said = null;
  for (const path of pathList) {
    try {
      said = await fileOpenOne(path);
    } catch (error) {
      failList.push(error.message);
    }
  }
  if (failList.length === 1) store.noticeSet('error', failList[0]);
  else if (failList.length) store.noticeSet('error', t('{count} of {total} files could not be opened. {first}', { count: failList.length, total: pathList.length, first: failList[0] }));
  else if (said && pathList.length === 1) store.noticeSet(...said);
});

export const save = (id, { isAs = false } = {}) => run('save', async () => {
  const capture = store.session.tabList.find((tab) => tab.id === (id ?? store.session.activeId));
  if (!capture || capture.kind !== 'image') return;
  let path = '';
  if (isAs || (store.valueOf('save.isAskEachTime') && !capture.saved)) {
    const plan = await call('capture/save/plan', { id: capture.id });
    const format = store.valueOf('save.format') === 'jpg' ? 'jpg' : 'png';
    path = await savePick({
      title: t('Save as'), defaultPath: plan.path,
      filterList: format === 'jpg' ? [{ name: 'JPEG', extensions: ['jpg'] }, { name: 'PNG', extensions: ['png'] }] : [{ name: 'PNG', extensions: ['png'] }, { name: 'JPEG', extensions: ['jpg'] }],
    });
    if (!path) return;
    if (!/\.(png|jpe?g)$/i.test(path)) path = `${path}.${format}`;
  }
  const answer = (capture.annotationList ?? []).length
    ? await callBytes('capture/save', { id: capture.id, path }, await picture(capture))
    : await call('capture/save', { id: capture.id, path });
  sessionSet(answer.session);
  store.noticeSet('success', t('Saved: {path}', { path: answer.path }), { label: t('Show in folder'), act: () => pathReveal(answer.path) });
});

export const saveAll = async () => {
  for (const tab of store.session.tabList.filter((one) => one.kind === 'image' && one.isDirty)) await save(tab.id);
};

// The file a capture was saved to, deleted (on Windows into the Recycle Bin): the capture stays a tab,
// its image kept; Save writes the file again where it was. To forget a capture too, its tab is closed
// and not reopened (what falls off the closed tabs is removed for good).
export const fileDelete = (id) => run('file', async () => {
  const capture = store.session.tabList.find((tab) => tab.id === (id ?? store.session.activeId));
  if (!capture) return;
  const answer = await call('capture/file/delete', { id: capture.id });
  sessionSet(answer.session);
  // a picture is kept by the app, and written again; a recording was its file alone
  store.noticeSet('success', answer.isRecycled ? t('Moved to the Recycle Bin: {path}', { path: answer.path }) : t('Deleted: {path}', { path: answer.path }),
    capture.kind === 'image' ? { label: t('Save it again'), act: () => { store.noticeSet(null); save(capture.id); } } : undefined);
});

// ---- release and the trash ---------------------------------------------------------------------

// Captures let go of (closed or open): one a file holds is removed for good, one holding what no file
// holds waits in the trash (trash.keepDays) to be restored
export const tabRelease = (id) => run('tab', async () => {
  const idList = Array.isArray(id) ? id : [id ?? store.session.activeId].filter(Boolean);
  if (!idList.length) return;
  const answer = await call('tab/release', { idList });
  sessionSet(answer.session);
  const releasedList = answer.releasedList ?? [];
  const trashCount = releasedList.filter((one) => one.to === 'trash').length;
  const days = answer.keepDays ?? 30;
  const text = releasedList.length === 1
    ? (trashCount ? t('Released: {name}. No file holds it: it waits in the trashbin {days} days.', { name: releasedList[0].name, days }) : t('Released: {name}. Its file holds it.', { name: releasedList[0].name }))
    : t('{count} released; {trashCount} wait in the trashbin {days} days.', { count: releasedList.length, trashCount, days });
  store.noticeSet('success', text, trashCount ? { label: t('Trashbin'), act: () => { store.noticeSet(null); store.dialog = { kind: 'trash' }; } } : undefined);
});

export const trashRestore = (id) => run('trash', async () => {
  sessionSet((await call('trash/restore', { id })).session);
});

export const trashDelete = (id) => run('trash', async () => {
  sessionSet((await call('trash/delete', { id })).session);
});

export const trashClear = () => run('trash', async () => {
  const answer = await call('trash/clear');
  sessionSet(answer.session);
  store.noticeSet('success', t('The trashbin is emptied: {count} removed for good.', { count: answer.count }));
  return true;
});

// ---- the data folder ---------------------------------------------------------------------------

// a folder a person types for the data: what it is read as, what it holds
export const dataInspect = (path) => call('data/inspect', { path });

// the data moved to another folder, and the app started again on it (the window's own work)
export const dataChange = (path, start, old) => run('dataDir', async () => {
  await windowInvoke('data_change', { path, start, old });
});

// The app forgets the file of a capture (Forget): a picture is bound to no file from then on (the file
// is left as it is; the picture holds what no file holds), a recording leaves the app with what was kept
// of it (its edit), its file left as it is
export const forget = (id) => run('file', async () => {
  const capture = store.session.tabList.find((tab) => tab.id === (id ?? store.session.activeId));
  if (!capture) return;
  const answer = await call('capture/forget', { id: capture.id });
  sessionSet(answer.session);
  store.noticeSet('success', answer.isRemoved
    ? t('Forgotten: {name}. Its file stays where it is.', { name: capture.name })
    : t('Forgotten: the file {path} stays where it is; the picture is bound to no file.', { path: answer.path }));
});

// screenshots taken with the editor left in sight (debugging the app itself): the setting
// capture.isWindowHidden turned the other way, at once
export const editorKeptToggle = () => run('settings', async () => {
  const isHidden = store.valueOf('capture.isWindowHidden') !== false;
  store.config = await call('config/set', { key: 'capture.isWindowHidden', value: !isHidden });
  store.noticeSet('info', isHidden ? t('Screenshots now keep the editor in sight.') : t('The editor is hidden while a screenshot is taken.'));
});

// A style of drawing chosen (color, line width, text size, text style): what is drawn next takes it, and
// the shapes selected take it at once, those it applies to (a text has no line width, a line no size).
// A run of changes of one style (a number dragged) is one step to undo.
export function styleApply(patch) {
  Object.assign(store.style, patch);
  const capture = store.active;
  const idSet = new Set(store.shapeIdSelectedList);
  if (!capture || capture.kind !== 'image' || !idSet.size) return;
  let isChanged = false;
  const next = toJS(capture.annotationList ?? []).map((shape) => {
    if (!idSet.has(shape.id)) return shape;
    const one = { ...shape };
    if ('color' in patch) one.color = patch.color;
    if ('width' in patch && shape.width !== undefined) one.width = patch.width;
    if ('size' in patch && shape.kind === 'text') one.size = patch.size;
    if ('textStyle' in patch && shape.kind === 'text') one.textStyle = patch.textStyle;
    if (JSON.stringify(one) !== JSON.stringify(shape)) isChanged = true;
    return one;
  });
  if (isChanged) annotationSet(capture, next, { mergeKey: `style:${Object.keys(patch).join(',')}:${[...idSet].join(',')}` });
}

// the style the drawing bar shows: of the first shape selected that has it, else what is drawn next
export function styleShownOf(key) {
  const capture = store.active;
  if (capture?.kind === 'image' && store.shapeIdSelectedList.length) {
    const idSet = new Set(store.shapeIdSelectedList);
    const shape = (capture.annotationList ?? []).find((one) => idSet.has(one.id) && one[key] !== undefined && (key !== 'width' || one.kind !== 'text'));
    if (shape) return shape[key];
  }
  return store.style[key];
}

// how a text follows its box resized (edit.textResize): its lines broken at the width, or its letters scaled
export const textResizeSet = (mode) => run('settings', async () => {
  store.config = await call('config/set', { key: 'edit.textResize', value: mode });
});

// a PNG saved keeps its drawing to be edited again when it is opened (save.isEditKept)
export const editKeptToggle = () => run('settings', async () => {
  const isKept = store.valueOf('save.isEditKept') === true;
  store.config = await call('config/set', { key: 'save.isEditKept', value: !isKept });
  store.noticeSet('info', isKept ? t('A PNG saved from now on holds the picture alone.') : t('A PNG saved from now on keeps its drawing: opened again, its shapes can be edited. What a shape covers stays in the file.'));
});

// ---- the edit of a recording -------------------------------------------------------------------

export const videoEditToggle = () => { store.isVideoEditShown = !store.isVideoEditShown; if (store.isVideoEditShown) store.isDrawShown = false; };

// what the edit keeps, kept with the recording (null: the whole video) until it is applied or the
// recording is let go of
export const videoEditKeep = (id, edit) => queued(async () => sessionSet((await call('capture/videoEdit/set', { id, edit })).session));

// the edit applied: over the file (the old one into the Recycle Bin) or as a new file the recording is bound to
export const videoApply = (id, mode, path) => run('video', async () => {
  await queue;
  const answer = await call('capture/video/apply', { id, mode, path: path ?? '' });
  sessionSet(answer.session);
  const cut = answer.video ?? {};
  const values = { path: answer.path, from: clockText(cut.startMs ?? 0), to: clockText(cut.endMs ?? 0) };
  // a gif cut at its frames is said as any cut: key frames are an mp4's
  const said = cut.isLossless && cut.format !== 'gif'
    ? (mode === 'replace' ? t('The video is cut at its key frames ({from} – {to}): {path}', values) : t('Saved as a new video, cut at its key frames ({from} – {to}): {path}', values))
    : (mode === 'replace' ? t('The video is cut: {path}', values) : t('Saved as a new video: {path}', values));
  store.noticeSet('success', said,
    { label: t('Show in folder'), act: () => pathReveal(answer.path) });
  return true;
});

export const reveal = (id) => run('file', async () => {
  const capture = store.session.tabList.find((tab) => tab.id === (id ?? store.session.activeId));
  if (capture?.saved?.path) await pathReveal(capture.saved.path);
});

// the shapes selected put on the clipboard, as a text any image of the app takes back (draw/clip.js)
async function shapesCopy() {
  const capture = store.active;
  const shapeList = toJS(store.shapeSelectedList);
  await clipboardTextSet(clipText(shapeList, capture));
  return shapeList;
}

// What is selected put on the clipboard: the shapes selected when there are some, else the image shown
// (the rectangle selected, when there is one).
export const copy = () => run('copy', async () => {
  const capture = store.active;
  if (!capture || capture.kind !== 'image') return;
  if (store.shapeSelectedList.length) {
    const shapeList = await shapesCopy();
    store.noticeSet('success', shapeList.length === 1 ? t('A shape is copied.') : t('{count} shapes are copied.', { count: shapeList.length }));
    return;
  }
  const selection = store.selection ? rectNormal(store.selection) : null;
  const blob = await picture(capture, selection);
  if (isWindow) await callBytes('shell/clipboard/copy', {}, blob);
  else await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
  store.noticeSet('success', selection ? t('The selection is copied.') : t('The image is copied.'));
});

// the shapes selected put on the clipboard and taken off the image
export const cut = () => run('copy', async () => {
  const capture = store.active;
  if (!capture || capture.kind !== 'image' || !store.shapeSelectedList.length) return;
  const shapeList = await shapesCopy();
  const idList = shapeList.map((shape) => shape.id);
  store.shapeIdSelectedList = [];
  annotationSet(capture, toJS(capture.annotationList ?? []).filter((shape) => !idList.includes(shape.id)));
  store.noticeSet('success', shapeList.length === 1 ? t('A shape is cut.') : t('{count} shapes are cut.', { count: shapeList.length }));
});

// What the clipboard holds, pasted: shapes copied from an image go onto the image shown, where they
// were (a step aside over the very shapes they came from), and are selected; an image becomes a tab.
export const paste = () => run('paste', async () => {
  const clip = clipRead(await clipboardTextGet());
  if (clip) {
    const capture = store.active;
    if (!capture || capture.kind !== 'image') throw new Error(t('The clipboard holds shapes: open an image to paste them onto.'));
    const placed = clipPlace(toJS(capture.annotationList ?? []), clip.shapeList, capture.width, capture.height, shapeIdNew);
    annotationSet(capture, [...toJS(capture.annotationList ?? []), ...placed]);
    store.shapeIdSelectedList = placed.map((shape) => shape.id);
    delete store.selectionById[capture.id];
    return;
  }
  if (isWindow) {
    sessionSet((await call('shell/clipboard/paste')).session);
    return;
  }
  for (const item of await navigator.clipboard.read()) {
    const type = item.types.find((one) => one.startsWith('image/'));
    if (type) {
      sessionSet((await callBytes('capture/add', { mode: 'paste' }, await item.getType(type))).session);
      return;
    }
  }
  throw new Error(t('The clipboard holds no image.'));
});

// ---- the view ----------------------------------------------------------------------------------

// the zoom that shows a whole image in the place it is drawn in, never larger than its pixels
export function zoomFitOf(capture) {
  const { width, height } = store.viewport;
  if (!capture || !width || !height) return 1;
  const ratio = window.devicePixelRatio || 1;
  return Math.min(1, ((width - 24) * ratio) / capture.width, ((height - 24) * ratio) / capture.height);
}

// the zoom of a tab: what was set for it, else its whole image in sight; 1 is a pixel of the image on a pixel of the screen
export function zoomOf(capture) {
  if (!capture) return 1;
  const set = store.zoomById[capture.id];
  return typeof set === 'number' ? set : zoomFitOf(capture);
}

export function zoomSet(value) {
  const capture = store.active;
  if (!capture) return;
  if (value === 'fit') delete store.zoomById[capture.id];
  else store.zoomById[capture.id] = Math.min(8, Math.max(0.05, value));
}

export function zoomStep(step) {
  const capture = store.active;
  if (!capture) return;
  const now = zoomOf(capture);
  const next = step > 0 ? ZOOM_LIST.find((zoom) => zoom > now + 0.001) : [...ZOOM_LIST].reverse().find((zoom) => zoom < now - 0.001);
  if (next) zoomSet(next);
}

export function shapeDelete() {
  const capture = store.active;
  const idList = store.shapeIdSelectedList;
  if (!capture || !idList.length) return false;
  store.shapeIdSelectedList = [];
  annotationSet(capture, toJS(capture.annotationList ?? []).filter((shape) => !idList.includes(shape.id)));
  return true;
}

// nothing selected: neither a rectangle of the image nor a shape (Ctrl+D)
export function deselect() {
  store.shapeIdSelectedList = [];
  delete store.selectionById[store.session.activeId];
}

// the tools of drawing shown or put away (the button Draw, View › Drawing tools): shown, the pen is in
// hand, ready to draw; put away, Select
export function drawToggle() {
  if (store.isDrawShown) {
    store.isDrawShown = false;
    store.tool = 'select';
  } else toolSet('pen');
}

export function toolSet(tool) {
  store.tool = tool;
  if (tool !== 'select') {
    store.isDrawShown = true;
    store.shapeIdSelectedList = [];
  }
}

// ---- settings ----------------------------------------------------------------------------------

// the language of the editor chosen (the button of the menu bar): written as the setting app.language
export const languageChoose = (id) => run('settings', async () => {
  languageSet(id);
  store.config = await call('config/set', { key: 'app.language', value: id });
});

const SETTINGS_FILTER = () => [{ name: t('Settings of Screen Capture'), extensions: ['yaml', 'yml', 'json'] }];

// what a person set (the settings and the keys they changed) written into a file they choose
export const settingsExport = () => run('settingsFile', async () => {
  const plan = await call('config/export/plan');
  let path = await savePick({ title: t('Export the settings'), defaultPath: plan.path, filterList: SETTINGS_FILTER() });
  if (!path) return;
  if (!/\.(ya?ml|json)$/i.test(path)) path = `${path}.yaml`;
  const answer = await call('config/export', { path });
  store.noticeSet('success', t('The settings are exported ({settingCount} settings, {keyCount} keys): {path}', { ...answer, path: answer.path }),
    { label: t('Show in folder'), act: () => pathReveal(answer.path) });
});

// a file of settings chosen and read: what taking it would change, shown before anything is changed
export const settingsImportRead = () => run('settingsFile', async () => {
  const path = await filePick({ title: t('Import settings'), name: t('Settings of Screen Capture'), extensionList: ['yaml', 'yml', 'json'] });
  if (!path) return;
  store.dialog = { kind: 'import', plan: await call('config/import/read', { path }) };
});

// a file of settings taken: mode replace (a restore: what it does not set goes back to its default) or merge
export const settingsImport = (path, mode) => run('settingsFile', async () => {
  const answer = await call('config/import', { path, mode });
  store.config = answer.config;
  store.hotkey = answer.hotkey;
  languageSet(answer.config.value?.['app.language']);
  store.globalList = (await windowInvoke('hotkey_global_state')) ?? [];
  store.noticeSet('success', t('Imported: {settingCount} settings and {keyCount} keys changed.', answer) + (answer.leftCount ? ` ${t('{leftCount} left out: this version does not take them.', answer)}` : ''));
  if (answer.keyCount) globalRefusedSay();
  return true;
});

// what a person changed in the settings, written: the keys of the config one by one, then the keys of the keyboard
export const settingsSave = (valueByKey, bindingList) => run('settings', async () => {
  let config = store.config;
  for (const [key, value] of Object.entries(valueByKey)) config = await call('config/set', { key, value });
  store.config = config;
  languageSet(config.value?.['app.language']);
  if (bindingList) {
    store.hotkey = await call('hotkey/set', { bindingList });
    store.globalList = (await windowInvoke('hotkey_global_state')) ?? [];
    globalRefusedSay();
  }
  return true;
});
