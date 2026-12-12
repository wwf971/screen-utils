// The two small windows of the area a recording reads (doc/scap_impl_ui.md#a-recording-going): the frame
// around the rectangle (record.html?frame=1) and the bar under it (record.html). Plain script. Neither is
// in the video: the window keeps them out of what is read of the screen.
//
//   ready       the rectangle chosen, not recording yet (record.startMode ready): the frame's handles
//               pull its edges and corners, its edge moves it; the bar: the grip (moves it), its size,
//               Start, Cancel
//   recording   the frame's edge and the bar's grip move it (its size is the video's); the bar: how long
//               it has recorded, Pause, Stop
//
// A drag is the window's (record_area_drag): it follows the pointer of the system in the pixels of the
// desktop, across screens of any scaling; the page says where it began and when it ends.
const tauri = window.__TAURI_INTERNALS__;
const root = document.getElementById('root');
const isFrame = new URLSearchParams(window.location.search).has('frame');
const EDGE = 10;
const WORDS = {
  ja: { Stop: '停止', Pause: '一時停止', 'Go on': '再開', Recording: '録画中', Paused: '一時停止中', Start: '録画開始', Cancel: 'キャンセル', 'Move the rectangle': '範囲を移動', Ready: '準備' },
  zh: { Stop: '停止', Pause: '暂停', 'Go on': '继续', Recording: '录制中', Paused: '已暂停', Start: '开始录制', Cancel: '取消', 'Move the rectangle': '移动区域', Ready: '就绪' },
};
let language = String(navigator.language ?? '').toLowerCase().slice(0, 2);
const t = (text) => WORDS[language]?.[text] ?? text;
const invoke = (command, param = {}) => tauri?.invoke(command, param);
let area = null;

// the language the editor is set to (app.language), else the system's
invoke('api_call', { name: 'config/get', param: {} }).then((answer) => {
  const said = answer?.data?.value?.['app.language'];
  if (said && said !== 'auto') { language = said; render(); }
}).catch(() => {});

// a drag begun on a handle: the window moves the area until the button is let go
function dragFrom(element, handle) {
  element.addEventListener('pointerdown', (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    element.setPointerCapture(event.pointerId);
    invoke('record_area_drag', { handle });
  });
  const end = () => invoke('record_area_drag_end');
  element.addEventListener('pointerup', end);
  element.addEventListener('lostpointercapture', end);
}

const HANDLE_LIST = [['nw', 0, 0, 'nwse-resize'], ['n', 0.5, 0, 'ns-resize'], ['ne', 1, 0, 'nesw-resize'], ['e', 1, 0.5, 'ew-resize'], ['se', 1, 1, 'nwse-resize'], ['s', 0.5, 1, 'ns-resize'], ['sw', 0, 1, 'nesw-resize'], ['w', 0, 0.5, 'ew-resize']];

function frameRender() {
  document.body.style.cssText = 'margin:0;background:transparent;';
  const isReady = area?.phase === 'ready';
  root.style.cssText = 'position:absolute;inset:0;';
  root.innerHTML = '';
  // the edge: pressed anywhere, it moves the rectangle
  const ring = document.createElement('div');
  ring.title = t('Move the rectangle');
  ring.style.cssText = `position:absolute;inset:0;cursor:move;background:${isReady ? 'rgba(255,59,48,0.10)' : 'transparent'};`;
  dragFrom(ring, 'move');
  root.appendChild(ring);
  // the line just outside the rectangle
  const line = document.createElement('div');
  line.style.cssText = `position:absolute;inset:${EDGE - 2}px;border:2px dashed #ff3b30;pointer-events:none;box-sizing:border-box;`;
  root.appendChild(line);
  if (!isReady) return;
  for (const [handle, fx, fy, cursor] of HANDLE_LIST) {
    const knob = document.createElement('div');
    knob.style.cssText = `position:absolute;width:${EDGE}px;height:${EDGE}px;box-sizing:border-box;background:#fff;border:2px solid #ff3b30;border-radius:2px;cursor:${cursor};`
      + `left:calc(${EDGE / 2}px + (100% - ${EDGE}px) * ${fx} - ${EDGE / 2}px);top:calc(${EDGE / 2}px + (100% - ${EDGE}px) * ${fy} - ${EDGE / 2}px);`;
    dragFrom(knob, handle);
    root.appendChild(knob);
  }
}

const BUTTON = 'height:26px;padding:0 10px;border-radius:5px;border:1px solid #555;background:#2e2e2e;color:inherit;font:inherit;cursor:pointer;white-space:nowrap';
const BUTTON_STRONG = 'height:26px;padding:0 12px;border-radius:5px;border:1px solid #b3261e;background:#d93025;color:#fff;font:inherit;font-weight:600;cursor:pointer;white-space:nowrap';
const clock = (ms) => `${String(Math.floor(ms / 60000)).padStart(2, '0')}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;

function barRender() {
  root.style.cssText = 'display:flex;align-items:center;gap:8px;height:100%;box-sizing:border-box;padding:0 8px;background:#1f1f1f;color:#f2f2f2;border:1px solid #000;border-radius:8px;';
  root.setAttribute('data-tauri-drag-region', '');
  const isReady = area?.phase === 'ready';
  const grip = `<span id="grip" title="${t('Move the rectangle')}" style="flex:none;display:flex;align-items:center;justify-content:center;width:22px;height:26px;border-radius:5px;cursor:move;color:#bbb;font-size:16px;background:#2e2e2e">✥</span>`;
  root.innerHTML = isReady
    ? `${grip}<span id="state" data-tauri-drag-region style="flex:1;white-space:nowrap;font-variant-numeric:tabular-nums;cursor:default">${t('Ready')} ${area.rect.width} x ${area.rect.height}</span>
       <button id="cancel" style="${BUTTON}">${t('Cancel')}</button>
       <button id="start" style="${BUTTON_STRONG}">● ${t('Start')}</button>`
    : `${grip}<span id="dot" style="width:10px;height:10px;border-radius:50%;background:#ff3b30;flex:none"></span>
       <span id="state" data-tauri-drag-region style="flex:1;white-space:nowrap;font-variant-numeric:tabular-nums;cursor:default">${t('Recording')} 00:00</span>
       <button id="pause" style="${BUTTON}">${t('Pause')}</button>
       <button id="stop" style="${BUTTON_STRONG}">${t('Stop')}</button>`;
  dragFrom(document.getElementById('grip'), 'move');
  if (isReady) {
    document.getElementById('start').addEventListener('click', () => invoke('command_run', { api: 'record/toggle', params: {} }));
    document.getElementById('cancel').addEventListener('click', () => invoke('record_area_cancel'));
    return;
  }
  document.getElementById('stop').addEventListener('click', () => invoke('command_run', { api: 'record/toggle', params: {} }));
  document.getElementById('pause').addEventListener('click', async () => { await invoke('command_run', { api: 'record/pause', params: {} }); poll(); });
}

function recordShow(state) {
  if (!state || area?.phase !== 'recording') return;
  const said = document.getElementById('state');
  if (!said) return;
  said.textContent = `${state.isPaused ? t('Paused') : t('Recording')} ${clock(state.timeMs ?? 0)}`;
  document.getElementById('pause').textContent = state.isPaused ? t('Go on') : t('Pause');
  document.getElementById('dot').style.opacity = state.isPaused ? '0.35' : '1';
}

let shownPhase = '';
function render() {
  shownPhase = area?.phase ?? '';
  if (isFrame) frameRender(); else barRender();
}

// the area as the window has it: drawn again when its phase changes; its size said while it is ready
function areaSet(next) {
  if (!next) return;
  const isPhaseChanged = next.phase !== shownPhase;
  area = next;
  if (isPhaseChanged) render();
  else if (!isFrame && area.phase === 'ready') {
    const said = document.getElementById('state');
    if (said) said.textContent = `${t('Ready')} ${area.rect.width} x ${area.rect.height}`;
  }
}

async function poll() {
  areaSet(await invoke('record_area_state'));
  if (!isFrame && area?.phase === 'recording') recordShow((await invoke('api_call', { name: 'record/state', param: {} }))?.data);
}

if (tauri) {
  import('@tauri-apps/api/event').then(({ listen }) => listen('scap:area', (event) => areaSet(event.payload))).catch(() => {});
}
// Escape before it records gives the area up
window.addEventListener('keydown', (event) => { if (event.key === 'Escape' && area?.phase === 'ready') invoke('record_area_cancel'); });
setInterval(poll, 250);
poll();
render();
