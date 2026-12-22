// The small window of a screenshot that waits (doc/scap_impl_ui.md#a-delay): how long until it is taken,
// Now, Cancel. Plain script. It is not in the picture, and never takes the focus: a menu opened for the
// picture stays open. The window counts (countdown_state); the page only says it.
const tauri = window.__TAURI_INTERNALS__;
const root = document.getElementById('root');
const WORDS = {
  ja: { 'Screenshot in': '撮影まで', Now: '今すぐ', Cancel: 'キャンセル', s: '秒' },
  zh: { 'Screenshot in': '距离截图', Now: '立即', Cancel: '取消', s: '秒' },
};
let language = String(navigator.language ?? '').toLowerCase().slice(0, 2);
const t = (text) => WORDS[language]?.[text] ?? text;
const invoke = async (command, param = {}) => tauri?.invoke(command, param);

const BUTTON = 'flex:none;height:26px;padding:0 10px;border-radius:5px;border:1px solid #555;background:#2e2e2e;color:inherit;font:inherit;cursor:pointer;white-space:nowrap';

// when it ends, on the clock of the page (a browser, with no window to ask, shows five seconds)
let endAt = performance.now() + 5000;

const leftText = () => {
  const seconds = Math.max(0, Math.ceil((endAt - performance.now()) / 1000));
  return seconds >= 60 ? `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}` : `${seconds} ${t('s')}`;
};

function render() {
  root.style.cssText = 'display:flex;align-items:center;gap:8px;height:100%;box-sizing:border-box;padding:0 9px 0 14px;background:#1f1f1f;color:#f2f2f2;border:1px solid #000;border-radius:8px;';
  root.setAttribute('data-tauri-drag-region', '');
  root.innerHTML = `<span data-tauri-drag-region style="flex:1;min-width:0;white-space:nowrap;cursor:default">${t('Screenshot in')} <b id="left" data-tauri-drag-region style="font-size:17px;font-variant-numeric:tabular-nums;margin-left:3px"></b></span>
    <button id="now" style="${BUTTON}">${t('Now')}</button>
    <button id="cancel" style="${BUTTON}">${t('Cancel')}</button>`;
  document.getElementById('now').addEventListener('click', () => invoke('countdown_end', { isNow: true }));
  document.getElementById('cancel').addEventListener('click', () => invoke('countdown_end', { isNow: false }));
  tick();
}

function tick() {
  const said = document.getElementById('left');
  const text = leftText();
  if (said.textContent !== text) said.textContent = text;
}

// the language the editor is set to (app.language), else the system's
invoke('api_call', { name: 'config/get', param: {} }).then((answer) => {
  const said = answer?.data?.value?.['app.language'];
  if (said && said !== 'auto') { language = said; render(); }
}).catch(() => {});
invoke('countdown_state').then((state) => { if (state) { endAt = performance.now() + state.leftMs; tick(); } }).catch(() => {});
render();
setInterval(tick, 100);
