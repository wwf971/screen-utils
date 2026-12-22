// What the editor holds while it is open (doc/scap_impl_ui.md#the-store): the session as the core keeps
// it (the tabs, the closed tabs), the config, the keys, and what is of the page alone: the tool in
// hand, the zoom of each tab, the rectangle selected, the shapes selected, what can be undone.
//
// The core is the truth of the tabs: every change of them is an api, whose answer is the session after
// it. What is drawn over an image changes here at once and is written after, in the order it happened.
import { observable, runInAction, toJS } from 'mobx';
import { ApiError, call, callBytes, clipboardTextGet, clipboardTextSet, fileUrl, isWindow, pathReveal, savePick, filePick, windowInvoke } from './api.js';
import { clipPlace, clipRead, clipText } from './draw/clip.js';
import { mosaicOf } from './draw/mosaic.js';
import { FILL_KIND_LIST, HIGHLIGHT_COLOR, MOSAIC_SIZE, mosaicSizeListOf, PAINT, rectNormal, shapeFillShown, shapeIdNew, shapeListSvg, shapeMove, shapeScale } from './draw/shape.js';
import { clockText } from '@wwf971/react-comp-misc/mui/timeline-data.js';
import { rangeListHas, selectionEmpty } from '@wwf971/react-comp-misc/mui/virtual-table-data.js';
import { sizeText } from '@wwf971/react-comp-misc/mui';
import { suffixOf } from './compress.js';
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
  // the tab whose name is being typed in its place (Rename of its menu, tab/rename)
  renameAskId: '',
  // the captures open shown as a table (view/table) instead of the tab shown, and the rows selected in it
  isTableShown: false,
  tableSelection: selectionEmpty(),
  // the compress mode shown (view/compress) in the place of the canvas, and the way chosen in it: kept
  // while the editor is open (method jpg | webp | png, its level, the scale of the pixels)
  isCompressShown: false,
  compress: { method: 'jpg', level: 80, scale: 1 },
  // what the next whiteboard is made of (its dialog), kept while the editor is open
  whiteboard: { width: 1920, height: 1080, color: '#ffffff', grid: 'none', gridSize: 24 },
  // the delay typed last (its dialog), kept while the editor is open
  delayCustom: 15,
  // color: the paint of a line (a color, mosaic, none: no line around a filled area); fill: the paint of
  // an area (none, a color, mosaic); mosaicSize: the blocks of a mosaic, in the pixels of the image;
  // eraser: the size of the eraser (its diameter), in the pixels of the image as the widths are;
  // textStyle: how a text is drawn, outline (a white edge and a shadow) | plain
  style: { color: COLOR_LIST[0], fill: PAINT.none, mosaicSize: MOSAIC_SIZE.default, width: 3, size: 20, eraser: 20, textStyle: 'outline' },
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
  // the seconds a screenshot waits before it is taken (capture.delaySeconds; 0: none)
  get delaySeconds() {
    return Number(store.config.value?.['capture.delaySeconds']) || 0;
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

// ---- the session of an answer, applied -----------------------------------------------------------
// Every answer of the core holds the whole session. Taken as it comes, each tab would be a new object at
// every change and the whole editor drawn again (felt where there are many tabs). Applied instead: a tab,
// a closed tab, a capture of the trashbin stays the object it is, and of it only what differs is changed;
// a list is another list only when what it holds, or its order, is another. What a capture holds below
// its own keys (its shapes, where it was saved) is taken whole when it differs: never changed inside.
const isObject = (value) => value !== null && typeof value === 'object';
const hasOwn = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

function valueSame(held, next) {
  if (held === next) return true;
  if (!isObject(held) || !isObject(next) || Array.isArray(held) !== Array.isArray(next)) return false;
  if (Array.isArray(held)) return held.length === next.length && held.every((one, at) => valueSame(one, next[at]));
  const keyList = Object.keys(next);
  return keyList.length === Object.keys(held).length && keyList.every((key) => hasOwn(held, key) && valueSame(held[key], next[key]));
}

// the keys of an object held made those of the one answered
function objectApply(held, next, listKeyList = []) {
  for (const key of Object.keys(next)) {
    if (listKeyList.includes(key) && Array.isArray(held[key]) && Array.isArray(next[key])) {
      const list = listApply(held[key], next[key]);
      if (list !== held[key]) held[key] = list;
    } else if (!valueSame(held[key], next[key])) held[key] = next[key];
  }
  for (const key of Object.keys(held)) if (!hasOwn(next, key)) delete held[key];
}

// a list of things with ids: those held before stay the objects they are; the list held, when it holds
// the same things in the same order
function listApply(held, next) {
  const heldById = new Map(held.map((one) => [one.id, one]));
  const idList = next.map((one) => one?.id);
  if (idList.some((id) => typeof id !== 'string') || new Set(idList).size !== idList.length) return valueSame(held, next) ? held : next;
  const list = next.map((one) => {
    const kept = heldById.get(one.id);
    if (!kept) return one;
    objectApply(kept, one);
    return kept;
  });
  return list.length === held.length && list.every((one, at) => one === held[at]) ? held : list;
}

// tabs shown by the page whose activation the core has not answered yet
let activatePending = 0;

export function sessionSet(session) {
  if (!session) return;
  // a tab shown a moment ago whose activation is still on its way stays shown: an answer to something
  // asked before it says the tab shown then
  if (activatePending > 0 && session.tabList.some((tab) => tab.id === store.session.activeId)) session.activeId = store.session.activeId;
  runInAction(() => objectApply(store.session, session, ['tabList', 'closedList', 'trashList']));
  for (const tab of store.session.tabList) if (tab.kind === 'image') historyOf(tab);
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

// A tab shown: at once here, then kept by the core. Shown again before the core answered (tabs gone
// through quickly), the answers on their way do not show the earlier ones again
export const tabActivate = (id) => {
  if (id === store.session.activeId) return;
  store.session.activeId = id;
  store.shapeIdSelectedList = [];
  activatePending += 1;
  queued(async () => {
    let answer;
    try {
      answer = await call('tab/activate', { id });
    } finally {
      activatePending -= 1;
    }
    sessionSet(answer.session);
  });
};
export const tabClose = (id) => run('tab', () => tabCall('tab/close', { id }));
export const tabCloseOthers = (id) => run('tab', () => tabCall('tab/closeOthers', { id }));
export const tabCloseAll = () => run('tab', () => tabCall('tab/closeAll', {}));
export const tabRestore = (id) => run('tab', () => tabCall('tab/restore', id ? { id } : {}));
export const tabMove = (id, index) => run('tab', () => tabCall('tab/move', { id, index }));
// A capture renamed (doc/scap_core.md#renaming): its tab, and the file it is bound to with it. The tab
// shows the name at once; refused (a file of that name is there, the file is held by another program),
// it takes its name back and says why
export const tabRename = (id, name) => run('tab', async () => {
  const capture = store.session.tabList.find((tab) => tab.id === id);
  if (!capture || !name.trim() || name === capture.name) return;
  const before = capture.name;
  capture.name = name.trim();
  try {
    const answer = await call('capture/name/set', { id, name });
    sessionSet(answer.session);
  } catch (error) {
    capture.name = before;
    if (error instanceof ApiError && error.code === -3) throw new Error(t('Another file of that folder is named {name} already: choose another name.', { name: name.trim() }));
    throw error;
  }
});
export const tabRenameAsk = (id) => {
  const capture = store.session.tabList.find((tab) => tab.id === (id ?? store.session.activeId));
  if (!capture) return;
  if (capture.id !== store.session.activeId) tabActivate(capture.id);
  store.renameAskId = capture.id;
};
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
    // the blocks of the mosaics, made of this image as the page makes them
    const mosaicBySize = Object.fromEntries(mosaicSizeListOf(shapeList).map((size) => [size, mosaicOf(image, size)]));
    const svg = new Blob([shapeListSvg(shapeList, part.w, part.h, { x: part.x, y: part.y }, mosaicBySize)], { type: 'image/svg+xml' });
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

const IMAGE_FILTER = () => [{ name: t('Images'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp'] }];

const OPEN_EXTENSION_LIST = ['png', 'jpg', 'jpeg', 'webp', 'bmp'];
const fileNameOf = (path) => String(path).split(/[\\/]/).pop();

// A file opened as a tab (File › Open, a file dropped on the window), by the core (capture/open): a
// file a tab holds shows that tab; what is no picture the app opens, or is broken, makes no tab. Answers
// what to say of it: [tone, text], or null
async function fileOpenOne(path) {
  const name = fileNameOf(path);
  const ext = name.includes('.') ? name.split('.').pop().toLowerCase() : '';
  if (!OPEN_EXTENSION_LIST.includes(ext)) throw new Error(t('{name} is not a picture this app opens: PNG, JPEG, WebP or BMP.', { name }));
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
  // a PNG keeping its drawing keeps the picture under it: what a mosaic or a fill hides is in the file
  const isHidingKept = store.valueOf('save.isEditKept') === true && /\.png$/i.test(answer.path ?? '') && (capture.annotationList ?? []).some((shape) => shapeFillShown(shape) || shape.color === PAINT.mosaic);
  store.noticeSet(isHidingKept ? 'info' : 'success', isHidingKept ? t('Saved: {path}. The drawing is kept editable in it, so what a mosaic or a fill hides is in the file too.', { path: answer.path }) : t('Saved: {path}', { path: answer.path }),
    { label: t('Show in folder'), act: () => pathReveal(answer.path) });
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

// how long every screenshot waits before it is taken (capture.delaySeconds; 0: at once)
export const delaySet = (seconds) => run('settings', async () => {
  store.config = await call('config/set', { key: 'capture.delaySeconds', value: seconds });
  store.noticeSet('info', seconds ? t('Screenshots are now taken {seconds} s after they are asked for.', { seconds }) : t('Screenshots are now taken at once.'));
});

const usesMosaic = (shape) => shape.color === PAINT.mosaic || shape.fill === PAINT.mosaic;

// A style of drawing chosen (color, fill, line width, text size, text style, the blocks of a mosaic):
// what is drawn next takes it, and the shapes selected take it at once, those it applies to (a text has
// no line width, a line no size, a fill is an area's; no line is for an area showing its fill, a mosaic
// for no highlighter). A run of changes of one style (a number dragged) is one step to undo.
export function styleApply(patch) {
  Object.assign(store.style, patch);
  // no line is for an area with a fill alone
  if (store.style.color === PAINT.none && store.style.fill === PAINT.none) store.style.color = COLOR_LIST[0];
  const capture = store.active;
  const idSet = new Set(store.shapeIdSelectedList);
  if (!capture || capture.kind !== 'image' || !idSet.size) return;
  let isChanged = false;
  const next = toJS(capture.annotationList ?? []).map((shape) => {
    if (!idSet.has(shape.id)) return shape;
    const one = { ...shape };
    if ('color' in patch) {
      const isFit = shape.kind === 'highlight' ? patch.color !== PAINT.mosaic && patch.color !== PAINT.none : patch.color !== PAINT.none || shapeFillShown(shape);
      if (isFit) one.color = patch.color;
    }
    if ('fill' in patch && FILL_KIND_LIST.includes(shape.kind)) {
      // a shape left with no line keeps one when its fill is taken away
      if (patch.fill === PAINT.none && shape.color === PAINT.none && shapeFillShown(shape)) one.color = COLOR_LIST[0];
      one.fill = patch.fill;
    }
    if ('width' in patch && shape.width !== undefined) one.width = patch.width;
    if ('size' in patch && shape.kind === 'text') one.size = patch.size;
    if ('textStyle' in patch && shape.kind === 'text') one.textStyle = patch.textStyle;
    if ('mosaicSize' in patch && usesMosaic(shape)) one.mosaicSize = patch.mosaicSize;
    // a shape given a mosaic takes the size of the bar
    if (usesMosaic(one) && one.mosaicSize === undefined) one.mosaicSize = store.style.mosaicSize;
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
    const selectedList = (capture.annotationList ?? []).filter((one) => idSet.has(one.id));
    // an area with no fill says none
    if (key === 'fill') {
      const area = selectedList.find((one) => FILL_KIND_LIST.includes(one.kind));
      if (area) return area.fill ?? PAINT.none;
    }
    if (key === 'mosaicSize') {
      const mosaic = selectedList.find(usesMosaic);
      if (mosaic) return mosaic.mosaicSize ?? MOSAIC_SIZE.default;
    }
    const shape = selectedList.find((one) => one[key] !== undefined && (key !== 'width' || one.kind !== 'text'));
    if (shape) return shape[key];
  }
  return store.style[key];
}

// Why no line cannot be chosen now ('' when it can): only an area showing its fill goes without a line,
// the shapes selected, else what the tool in hand draws
export function lineNoneWhyNot() {
  const capture = store.active;
  if (capture?.kind === 'image' && store.shapeIdSelectedList.length) {
    const idSet = new Set(store.shapeIdSelectedList);
    return (capture.annotationList ?? []).some((one) => idSet.has(one.id) && shapeFillShown(one)) ? '' : t('Only a filled area goes without a line: give the shape a fill first.');
  }
  if (!FILL_KIND_LIST.includes(store.tool)) return t('Only a rectangle, an ellipse or a lasso goes without a line, when it is filled.');
  return store.style.fill === PAINT.none ? t('Only a filled area goes without a line: choose a fill first.') : '';
}

// whether the bar shows the size of the blocks of a mosaic: a mosaic is chosen, or a shape selected shows one
export function isMosaicShown() {
  const capture = store.active;
  if (capture?.kind === 'image' && store.shapeIdSelectedList.length) {
    const idSet = new Set(store.shapeIdSelectedList);
    if ((capture.annotationList ?? []).some((one) => idSet.has(one.id) && usesMosaic(one))) return true;
  }
  return store.style.color === PAINT.mosaic || store.style.fill === PAINT.mosaic;
}

// What is done to the rectangle selected (Select, a drag over the image): a shape made where it is, and
// selected; the rectangle let go. mosaic: the picture under it in blocks; cover: filled with the color of
// the bar (black when that is no color); frame: a rectangle drawn around it in the color and the width of
// the bar; highlight: a highlighted area over it
export const SELECTION_ACT_LIST = ['mosaic', 'cover', 'frame', 'highlight'];
export function selectionAct(act) {
  const capture = store.active;
  const selection = store.selection;
  if (!capture || capture.kind !== 'image' || !selection) return;
  const rect = rectNormal(selection);
  const color = store.style.color;
  const isColor = color !== PAINT.mosaic && color !== PAINT.none;
  const base = { id: shapeIdNew(), x: rect.x, y: rect.y, w: rect.w, h: rect.h, width: store.style.width };
  const shape = act === 'mosaic' ? { ...base, kind: 'rect', color: PAINT.none, fill: PAINT.mosaic, mosaicSize: store.style.mosaicSize }
    : act === 'cover' ? { ...base, kind: 'rect', color: PAINT.none, fill: isColor ? color : '#0a0a0a' }
      : act === 'frame' ? { ...base, kind: 'rect', color: color === PAINT.none ? COLOR_LIST[0] : color, fill: PAINT.none, ...(color === PAINT.mosaic ? { mosaicSize: store.style.mosaicSize } : {}) }
        : { ...base, kind: 'highlight', color: isColor && color !== '#0a0a0a' && color !== '#ffffff' ? color : HIGHLIGHT_COLOR };
  annotationSet(capture, [...toJS(capture.annotationList ?? []), shape]);
  delete store.selectionById[capture.id];
  store.shapeIdSelectedList = [shape.id];
}

// What a press on a drawing does with a drawing tool in hand (edit.mode, the drawing bar's switch):
// everyday, it selects the drawing (a drag moves it); precise, the tool draws there as anywhere
export const pressModeSet = (mode) => run('settings', async () => {
  store.config = await call('config/set', { key: 'edit.mode', value: mode });
});
export const pressModeToggle = () => pressModeSet(store.isEveryday ? 'precise' : 'everyday');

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

export const videoEditToggle = () => { store.isVideoEditShown = !store.isVideoEditShown; if (store.isVideoEditShown) { store.isDrawShown = false; store.isCompressShown = false; } };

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
// (the rectangle selected, when there is one), with the name of its tab: who pastes it can call it so
// (the window alone: a browser keeps no more than the pixels of what it copies).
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
  if (isWindow) await callBytes('shell/clipboard/copy', { name: capture.name }, blob);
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

// ---- sent to a folder --------------------------------------------------------------------------

// The captures a sending is of (doc/scap_core.md#sent-to-a-folder): the rows selected in the table while
// it is shown, else the tab shown
export function sendIdList() {
  if (store.isTableShown) return store.session.tabList.filter((tab, at) => rangeListHas(store.tableSelection.rangeList, at)).map((tab) => tab.id);
  return store.session.activeId ? [store.session.activeId] : [];
}

// the dialog sending captures to a folder: a folder found through File Search or gone through, files of
// the same name there chosen for
export function sendAsk(idList = sendIdList()) {
  if (idList.length) store.dialog = { kind: 'send', idList };
}

// whether File Search can find a folder now: { isFound, why, isStartable }
export const fileSearchState = () => call('fileSearch/state');
export const fileSearchStart = () => run('fileSearch', () => call('fileSearch/start'));
export const folderSearch = (text) => call('folder/search', { text, limit: 200 });
export const folderList = (path) => call('folder/list', { path });
// a new folder made where captures are sent: what refuses it said in the page's words
export const folderMake = (parent, name) => call('folder/make', { parent, name }).catch((error) => {
  if (error instanceof ApiError && error.code === -3) throw new Error(t('A folder or a file named {name} is there already.', { name }));
  if (error instanceof ApiError && error.code === -1) throw new Error(t('A folder cannot be named {name}: it holds a mark no file name has (such as / : * ?), or ends with a dot.', { name }));
  throw error;
});
export const folderPlaces = () => call('folder/places');
export const sendPlan = (idList, folder, mode) => call('capture/send/plan', { idList, folder, mode });

// The captures of a plan sent, each as the plan and the choices for files of the same name say
// (choiceById: replace | both | skip). A picture written there (never saved, or changed since) is
// handed in as it is seen, with what is drawn over it. What happened is said once, with what failed.
export const sendRun = (plan, choiceById) => run('send', async () => {
  const countByResult = { moved: 0, copied: 0, saved: 0, skipped: 0 };
  const failList = [];
  let pathLast = '';
  for (const item of plan.itemList) {
    if (item.problem) continue;
    const onClash = item.clash ? choiceById[item.id] ?? 'skip' : '';
    if (onClash === 'skip') { countByResult.skipped += 1; continue; }
    const capture = store.session.tabList.find((tab) => tab.id === item.id);
    if (!capture) continue;
    const param = { id: item.id, folder: plan.folder, mode: plan.mode, onClash };
    try {
      const isPicture = capture.kind === 'image' && (item.action === 'save' || item.isChanged) && (capture.annotationList ?? []).length;
      const answer = isPicture ? await callBytes('capture/send', param, await picture(capture)) : await call('capture/send', param);
      sessionSet(answer.session);
      countByResult[answer.result] = (countByResult[answer.result] ?? 0) + 1;
      if (answer.path) pathLast = answer.path;
    } catch (error) {
      failList.push(`${capture.name}: ${error.message}`);
    }
  }
  const what = [
    countByResult.moved ? t('{count} moved', { count: countByResult.moved }) : '',
    countByResult.copied ? t('{count} copied', { count: countByResult.copied }) : '',
    countByResult.saved ? t('{count} saved there', { count: countByResult.saved }) : '',
    countByResult.skipped ? t('{count} skipped', { count: countByResult.skipped }) : '',
  ].filter(Boolean).join(t(', '));
  const said = what ? t('Sent to {folder}: {what}.', { folder: plan.folder, what }) : '';
  if (failList.length) store.noticeSet('error', [said, t('{count} could not be sent. {first}', { count: failList.length, first: failList[0] })].filter(Boolean).join(' '));
  else store.noticeSet('success', said, pathLast ? { label: t('Show in folder'), act: () => pathReveal(pathLast) } : undefined);
  return true;
});

// ---- a whiteboard ------------------------------------------------------------------------------

// A whiteboard made (doc/scap_core.md#a-whiteboard): a new tab of one color, its whole picture in sight,
// the pen in hand (white on a dark ground, when black was the color)
export const whiteboardMake = () => run('whiteboard', async () => {
  const { width, height, color, grid, gridSize } = store.whiteboard;
  const answer = await call('capture/blank', { width, height, color, grid, gridSize });
  sessionSet(answer.session);
  store.isTableShown = false;
  store.isCompressShown = false;
  delete store.zoomById[answer.id];
  const hex = color.replace('#', '');
  const isDark = [0, 2, 4].map((at) => parseInt(hex.slice(at, at + 2), 16) || 0).reduce((sum, value, at) => sum + value * [299, 587, 114][at], 0) < 128000;
  if (isDark && ['#0a0a0a', PAINT.none].includes(store.style.color)) store.style.color = '#ffffff';
  if (!isDark && store.style.color === '#ffffff') store.style.color = COLOR_LIST[0];
  toolSet('pen');
  return true;
});

// ---- compressed --------------------------------------------------------------------------------

// the compress mode in the place of the canvas, or the canvas again (a mode, as Draw is)
export function compressToggle() {
  store.isCompressShown = !store.isCompressShown;
  if (store.isCompressShown) {
    store.isDrawShown = false;
    store.isTableShown = false;
    store.isVideoEditShown = false;
    store.tool = 'select';
    store.shapeIdSelectedList = [];
  }
}

const FORMAT_WORD = { jpg: 'JPEG', webp: 'WebP', png: 'PNG' };
const folderOf = (path) => path.replace(/[\\/][^\\/]*$/, '');

// A candidate of the compress mode saved (doc/scap_core.md#compressed), its bytes written as they are:
// in place (replace: the capture's file, another format changing its extension; the capture's image
// becomes those pixels, one step to undo), or as a new image (new: where a person chooses, beside the
// capture's file at first; a tab of its own). The mode is left after it.
export const compressApply = (capture, candidate, mode) => run('compress', async () => {
  let path = '';
  if (mode === 'new') {
    const plan = await call('capture/save/plan', { id: capture.id });
    const dir = capture.saved?.path ? folderOf(capture.saved.path) : plan.dir;
    const separator = dir.includes('\\') ? '\\' : '/';
    const ext = candidate.method;
    path = await savePick({ title: t('Save as a new image'), defaultPath: `${dir}${dir.endsWith(separator) ? '' : separator}${capture.name}_${suffixOf(candidate)}.${ext}`, filterList: [{ name: FORMAT_WORD[ext], extensions: [ext] }] });
    if (!path) return false;
    if (!path.toLowerCase().endsWith(`.${ext}`)) path = `${path}.${ext}`;
  }
  const answer = await callBytes('capture/compress/apply', { id: capture.id, mode, format: candidate.method, path }, candidate.blob);
  sessionSet(answer.session);
  if (mode === 'replace') {
    const changed = store.session.tabList.find((tab) => tab.id === capture.id);
    if (changed) historyPush(changed);
    delete store.selectionById[capture.id];
  }
  store.isCompressShown = false;
  const values = { path: answer.path, size: sizeText(answer.size), old: answer.oldPath };
  store.noticeSet('success', mode === 'new' ? t('Saved as a new image: {path} ({size}).', values)
    : answer.oldPath ? t('Compressed in place: {path} ({size}). The old file {old} went to the Recycle Bin.', values) : t('Compressed in place: {path} ({size}).', values),
  { label: t('Show in folder'), act: () => pathReveal(answer.path) });
  return true;
});

// the captures open shown as a table, or the tab shown again
export function tableToggle() {
  store.isTableShown = !store.isTableShown;
  if (store.isTableShown) {
    store.isCompressShown = false;
    store.isDrawShown = false;
    store.tool = 'select';
    const at = store.activeIndex;
    store.tableSelection = at >= 0 ? { rangeList: [[at, at]], focus: at, anchor: at } : selectionEmpty();
  }
}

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
  // a tool to draw with: the canvas again
  if (tool !== 'select') store.isCompressShown = false;
  // a tool drawing no area draws a line: none is no paint of it
  if (store.style.color === PAINT.none && !FILL_KIND_LIST.includes(tool) && tool !== 'select' && tool !== 'erase') store.style.color = COLOR_LIST[0];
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
