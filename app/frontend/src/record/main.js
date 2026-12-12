// The two small windows of a recording (doc/scap_impl_ui.md#a-recording-going): the frame around the
// rectangle recorded (record.html?frame=1: a line the pointer passes through), and the bar under it
// (record.html): how long it has recorded, pause, stop. Plain script. Neither is in the video: the
// window keeps them out of what is read of the screen.
const tauri = window.__TAURI_INTERNALS__;
const root = document.getElementById('root');
const isFrame = new URLSearchParams(window.location.search).has('frame');
const WORDS = {
  ja: { Stop: '停止', Pause: '一時停止', 'Go on': '再開', Recording: '録画中', Paused: '一時停止中' },
  zh: { Stop: '停止', Pause: '暂停', 'Go on': '继续', Recording: '录制中', Paused: '已暂停' },
};
const language = String(navigator.language ?? '').toLowerCase().slice(0, 2);
const t = (text) => WORDS[language]?.[text] ?? text;

if (isFrame) {
  document.body.style.cssText = 'margin:0;background:transparent;';
  root.style.cssText = 'position:absolute;inset:0;box-sizing:border-box;border:2px dashed #ff3b30;pointer-events:none;';
} else {
  root.style.cssText = 'display:flex;align-items:center;gap:8px;height:100%;box-sizing:border-box;padding:0 8px;background:#1f1f1f;color:#f2f2f2;border:1px solid #000;border-radius:8px;';
  root.setAttribute('data-tauri-drag-region', '');
  root.innerHTML = `
    <span id="dot" style="width:10px;height:10px;border-radius:50%;background:#ff3b30;flex:none"></span>
    <span id="state" data-tauri-drag-region style="flex:1;white-space:nowrap;font-variant-numeric:tabular-nums;cursor:default">${t('Recording')} 00:00</span>
    <button id="pause" style="height:26px;padding:0 10px;border-radius:5px;border:1px solid #555;background:#2e2e2e;color:inherit;font:inherit;cursor:pointer;white-space:nowrap">${t('Pause')}</button>
    <button id="stop" style="height:26px;padding:0 12px;border-radius:5px;border:1px solid #b3261e;background:#d93025;color:#fff;font:inherit;font-weight:600;cursor:pointer;white-space:nowrap">${t('Stop')}</button>`;
  const clock = (ms) => `${String(Math.floor(ms / 60000)).padStart(2, '0')}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;
  const show = (state) => {
    if (!state) return;
    document.getElementById('state').textContent = `${state.isPaused ? t('Paused') : t('Recording')} ${clock(state.timeMs ?? 0)}`;
    document.getElementById('pause').textContent = state.isPaused ? t('Go on') : t('Pause');
    document.getElementById('dot').style.opacity = state.isPaused ? '0.35' : '1';
  };
  document.getElementById('stop').addEventListener('click', () => tauri?.invoke('command_run', { api: 'record/toggle', params: {} }));
  document.getElementById('pause').addEventListener('click', async () => { await tauri?.invoke('command_run', { api: 'record/pause', params: {} }); poll(); });
  const poll = async () => {
    const answer = await tauri?.invoke('api_call', { name: 'record/state', param: {} });
    show(answer?.data);
  };
  setInterval(poll, 250);
  poll();
}
