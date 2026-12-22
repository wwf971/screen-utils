// The commands of the app run from the editor (doc/scap_impl_hotkey.md#commands): a menu, a button of
// the toolbar and a key all come here with the name of a command. What acts on the screen and on the
// app as a whole (a capture, a recording, the window, quitting) is the window's own work; the rest acts
// on what the editor shows.
import { call, isWindow, windowInvoke } from './api.js';
import { t } from './i18n.js';
import {
  copy, crop, cut, delaySet, deselect, editorKeptToggle, fileDelete, fileOpen, forget, tabRelease, videoEditToggle, paste, redo, reveal, run, save, saveAll, selectionAct, sendAsk, sendIdList, sessionSet, tableToggle, compressToggle, pressModeToggle, settingsExport, settingsImportRead, shapeDelete, store, tabClose, tabCloseAll, tabCloseOthers,
  tabRenameAsk, tabRestore, tabStep, toolSet, undo, zoomSet, zoomStep,
} from './store.js';

// what the window runs itself, whatever program has the focus
const WINDOW_COMMAND_LIST = ['capture/region', 'capture/screen', 'capture/window', 'capture/repeat', 'record/toggle', 'record/pause', 'window/show', 'app/quit'];

// a screenshot of a browser waits for the delay set as the window's does (with no countdown shown)
const delayWait = () => new Promise((resolve) => { setTimeout(resolve, store.delaySeconds * 1000); });

// in a browser there is no screen to choose a rectangle on: a fixed one of the stand-in screen is taken
async function browserRun(api) {
  if (api.startsWith('capture/') && store.delaySeconds) await delayWait();
  if (api === 'capture/region') sessionSet((await call('capture/take', { mode: 'region', rect: { x: 180, y: 90, width: 1000, height: 640 } })).session);
  else if (api === 'capture/screen') sessionSet((await call('capture/take', { mode: 'screen' })).session);
  else if (api === 'capture/window') sessionSet((await call('capture/take', { mode: 'window' })).session);
  else if (api === 'capture/repeat') sessionSet((await call('capture/take', { mode: 'repeat' })).session);
  else if (api === 'record/toggle') {
    if (store.recording) {
      sessionSet((await call('record/stop')).session);
      store.recording = null;
    } else store.recording = await call('record/start', { rect: { x: 0, y: 700, width: 640, height: 200 } });
  } else if (api === 'record/pause') store.recording = await call('record/pause', {});
}

export function commandRun(api, params = {}) {
  if (WINDOW_COMMAND_LIST.includes(api)) {
    return run('command', () => (isWindow ? windowInvoke('command_run', { api, params }) : browserRun(api)));
  }
  const active = store.active;
  switch (api) {
    case 'file/open': return fileOpen();
    case 'file/new': store.dialog = { kind: 'whiteboard' }; return undefined;
    case 'file/save': return save();
    case 'file/saveAs': return save(undefined, { isAs: true });
    case 'file/saveAll': return saveAll();
    case 'file/reveal': return reveal();
    case 'file/send': return sendAsk();
    case 'view/table': return tableToggle();
    case 'view/compress': return compressToggle();
    case 'file/delete': return fileDelete();
    case 'file/forget': return forget();
    // the delay before a screenshot: the one given, else typed
    case 'capture/delay':
      if (typeof params?.seconds === 'number') return delaySet(params.seconds);
      store.dialog = { kind: 'delay' };
      return undefined;
    case 'capture/editorKept': return editorKeptToggle();
    case 'view/videoEdit': return videoEditToggle();
    case 'edit/undo': return undo();
    case 'edit/redo': return redo();
    case 'edit/copy': return copy();
    case 'edit/cut': return cut();
    case 'edit/paste': return paste();
    case 'edit/delete': return shapeDelete();
    case 'edit/deselect': return deselect();
    case 'edit/crop': return crop();
    // what is done to the rectangle selected: a shape made over it
    case 'edit/mosaic': case 'edit/cover': case 'edit/frame': case 'edit/highlight': return selectionAct(api.slice('edit/'.length));
    case 'edit/resize': store.dialog = { kind: 'resize' }; return undefined;
    case 'edit/pressMode': return pressModeToggle();
    case 'tab/close': return active ? tabClose(active.id) : undefined;
    case 'tab/closeOthers': return active ? tabCloseOthers(active.id) : undefined;
    case 'tab/closeAll': return tabCloseAll();
    case 'tab/release': return active ? tabRelease(active.id) : undefined;
    case 'tab/rename': return tabRenameAsk();
    case 'tab/trash': store.dialog = { kind: 'trash' }; return undefined;
    case 'tab/restore': return tabRestore();
    case 'tab/next': return tabStep(1);
    case 'tab/previous': return tabStep(-1);
    case 'view/zoomIn': return zoomStep(1);
    case 'view/zoomOut': return zoomStep(-1);
    case 'view/zoomActual': return zoomSet(1);
    case 'view/zoomFit': return zoomSet('fit');
    case 'settings/open': store.dialog = { kind: 'settings', tab: params?.tab }; return undefined;
    case 'settings/export': return settingsExport();
    case 'settings/import': return settingsImportRead();
    default:
      if (api.startsWith('tool/')) {
        // Escape first leaves the compress mode, lets go of what is selected, then of the tool in hand
        if (api === 'tool/select' && store.isCompressShown) return compressToggle();
        if (api === 'tool/select' && (store.shapeIdSelectedList.length || store.selection)) {
          deselect();
          return undefined;
        }
        return toolSet(api.slice('tool/'.length));
      }
      store.noticeSet('error', t('There is no command {api}.', { api }));
      return undefined;
  }
}

// why a capture cannot be forgotten now ('' when it can): a picture bound to no file has nothing to forget
export function forgetWhyNot(capture) {
  if (!capture) return t('No capture is open.');
  if (capture.kind === 'image' && !capture.saved) return t('It is bound to no file.');
  return '';
}

// why the file of a capture cannot be deleted now ('' when it can)
export function fileDeleteWhyNot(capture) {
  if (!capture) return t('No capture is open.');
  if (!capture.saved) return capture.deleted ? t('Its file is deleted already.') : t('It is not saved yet.');
  if (!capture.isFileFound) return t('Its file is no longer there.');
  return '';
}

// why a command cannot be run now ('' when it can): said under the pointer of a control greyed out
export function commandWhyNot(api) {
  const active = store.active;
  const isImage = active?.kind === 'image';
  const needImage = () => (!active ? t('No capture is open.') : !isImage ? t('A recording has no image to change.') : '');
  switch (api) {
    // a capture whose file was deleted is saved again where it was
    case 'file/save': return needImage() || (!active.isDirty && !active.deleted ? t('Nothing changed since it was saved.') : '');
    case 'file/delete': return fileDeleteWhyNot(active);
    case 'file/forget': return forgetWhyNot(active);
    case 'view/videoEdit': return !active ? t('No capture is open.') : active.kind !== 'record' ? t('A picture is drawn over (Draw); Edit is for a recording.') : active.isFileFound === false ? t('Its file is no longer there.') : '';
    case 'file/saveAs': case 'edit/copy': case 'edit/resize': case 'view/zoomIn': case 'view/zoomOut': case 'view/zoomActual': case 'view/zoomFit': return needImage();
    case 'file/saveAll': return store.session.tabList.some((tab) => tab.isDirty) ? '' : t('Every capture is saved.');
    case 'file/reveal': return !active ? t('No capture is open.') : !active.saved?.path ? t('It is not saved yet.') : '';
    case 'file/send': return sendIdList().length ? '' : store.isTableShown ? t('Select captures in the table first.') : t('No capture is open.');
    case 'view/table': return store.session.tabList.length || store.isTableShown ? '' : t('No capture is open.');
    case 'view/compress': return store.isCompressShown ? '' : needImage();
    case 'edit/crop': case 'edit/mosaic': case 'edit/cover': case 'edit/frame': case 'edit/highlight': return needImage() || (!store.selection ? t('Drag a rectangle over the image with Select first.') : '');
    case 'edit/delete': case 'edit/cut': return needImage() || (!store.shapeIdSelectedList.length ? t('Nothing drawn is selected.') : '');
    case 'edit/deselect': return store.shapeIdSelectedList.length || store.selection ? '' : t('Nothing is selected.');
    case 'tab/close': case 'tab/closeAll': case 'tab/release': case 'tab/rename': return active ? '' : t('No capture is open.');
    case 'tab/closeOthers': return store.session.tabList.length > 1 ? '' : t('There is no other tab.');
    case 'tab/next': case 'tab/previous': return store.session.tabList.length > 1 ? '' : t('There is no other tab.');
    case 'tab/restore': return store.session.closedList.length ? '' : t('No closed tab is left to reopen.');
    case 'capture/repeat': return store.session.rectLast ? '' : t('No rectangle was captured yet.');
    case 'record/pause': return store.recording ? '' : t('Nothing is being recorded.');
    default: return '';
  }
}
