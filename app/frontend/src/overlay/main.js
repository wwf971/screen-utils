// The frozen screen a rectangle is chosen on (doc/scap_impl_ui.md#choosing-a-rectangle): one window a
// screen, as large as the screen, showing the screen as it was when the capture was asked for. A drag
// chooses the rectangle; letting go takes it. Escape, or the right button, gives up.
//
// Plain script, no library: the page is there the moment a key asks for it. It draws on a canvas of the
// screen's own pixels (a point of the pointer is a pixel of the screen), with what is outside the
// rectangle dimmed, the size of the rectangle said beside it, and a magnifier beside the pointer for the
// last pixel.
const tauri = window.__TAURI_INTERNALS__;
const canvas = document.getElementById('screen');
const context = canvas.getContext('2d', { alpha: false });

let job = null; // { token, mode, screen: { id, rect, scale }, image }
let start = null;
let pointer = { x: 0, y: 0 };
let isShown = false;

const ratio = () => window.devicePixelRatio || 1;
// where a pointer is, in the pixels of the screen
const pixelOf = (event) => ({ x: Math.round(event.clientX * ratio()), y: Math.round(event.clientY * ratio()) });
const rectOf = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) });

function label(text, x, y) {
  const unit = ratio();
  context.font = `${12 * unit}px 'Segoe UI', 'Yu Gothic UI', sans-serif`;
  const width = context.measureText(text).width + 12 * unit;
  const height = 20 * unit;
  const left = Math.min(Math.max(x, 2), canvas.width - width - 2);
  const top = Math.min(Math.max(y, 2), canvas.height - height - 2);
  context.fillStyle = 'rgba(20,20,20,0.82)';
  context.fillRect(left, top, width, height);
  context.fillStyle = '#ffffff';
  context.textBaseline = 'middle';
  context.fillText(text, left + 6 * unit, top + height / 2 + unit / 2);
}

function magnifier() {
  const unit = ratio();
  const zoom = 6;
  const cellCount = 21; // pixels of the screen shown across it
  const size = cellCount * zoom * unit;
  let left = pointer.x + 22 * unit;
  let top = pointer.y + 22 * unit;
  if (left + size > canvas.width) left = pointer.x - 22 * unit - size;
  if (top + size + 22 * unit > canvas.height) top = pointer.y - 22 * unit - size - 22 * unit;
  context.save();
  context.imageSmoothingEnabled = false;
  context.fillStyle = '#000';
  context.fillRect(left, top, size, size);
  const half = (cellCount - 1) / 2;
  context.drawImage(job.image, pointer.x - half, pointer.y - half, cellCount, cellCount, left, top, size, size);
  // the pixel under the pointer, and the cross through it
  const cell = zoom * unit;
  context.strokeStyle = 'rgba(255,255,255,0.85)';
  context.lineWidth = 1;
  context.strokeRect(left + half * cell + 0.5, top + half * cell + 0.5, cell - 1, cell - 1);
  context.strokeStyle = 'rgba(0,0,0,0.9)';
  context.lineWidth = unit;
  context.strokeRect(left - unit / 2, top - unit / 2, size + unit, size + unit);
  context.restore();
  label(`${job.screen.rect.x + pointer.x}, ${job.screen.rect.y + pointer.y}`, left, top + size + 2 * unit);
}

function draw() {
  if (!job?.image) return;
  const unit = ratio();
  context.imageSmoothingEnabled = false;
  context.drawImage(job.image, 0, 0, canvas.width, canvas.height);
  const rect = start ? rectOf(start, pointer) : null;
  context.fillStyle = 'rgba(0,0,0,0.32)';
  if (rect && rect.width > 0 && rect.height > 0) {
    // everything but the rectangle is dimmed
    context.fillRect(0, 0, canvas.width, rect.y);
    context.fillRect(0, rect.y + rect.height, canvas.width, canvas.height - rect.y - rect.height);
    context.fillRect(0, rect.y, rect.x, rect.height);
    context.fillRect(rect.x + rect.width, rect.y, canvas.width - rect.x - rect.width, rect.height);
    context.strokeStyle = job.mode === 'record' ? '#ff3b30' : '#2b7fff';
    context.lineWidth = unit;
    context.strokeRect(rect.x - unit / 2, rect.y - unit / 2, rect.width + unit, rect.height + unit);
    label(`${rect.width} x ${rect.height}`, rect.x, rect.y - 24 * unit < 0 ? rect.y + 4 * unit : rect.y - 24 * unit);
  } else {
    context.fillRect(0, 0, canvas.width, canvas.height);
    // the lines through the pointer
    context.strokeStyle = 'rgba(255,255,255,0.75)';
    context.lineWidth = 1;
    context.beginPath();
    context.moveTo(pointer.x + 0.5, 0);
    context.lineTo(pointer.x + 0.5, canvas.height);
    context.moveTo(0, pointer.y + 0.5);
    context.lineTo(canvas.width, pointer.y + 0.5);
    context.stroke();
  }
  magnifier();
}

let isDrawAsked = false;
function drawAsk() {
  if (isDrawAsked) return;
  isDrawAsked = true;
  requestAnimationFrame(() => { isDrawAsked = false; draw(); });
}

function end(command, param) {
  const token = job?.token;
  job = null;
  start = null;
  isShown = false;
  if (token) tauri.invoke(command, { token, ...param });
}

window.addEventListener('pointermove', (event) => { pointer = pixelOf(event); if (isShown) drawAsk(); });
window.addEventListener('pointerdown', (event) => {
  if (!job) return;
  if (event.button === 2) { end('overlay_cancel', {}); return; }
  if (event.button !== 0) return;
  pointer = pixelOf(event);
  start = pointer;
  drawAsk();
});
window.addEventListener('pointerup', (event) => {
  if (!job || event.button !== 0 || !start) return;
  pointer = pixelOf(event);
  const rect = rectOf(start, pointer);
  start = null;
  // a press without a drag chooses nothing: the choosing goes on
  if (rect.width < 3 || rect.height < 3) { drawAsk(); return; }
  end('overlay_done', { screenId: job.screen.id, mode: job.mode, rect });
});
window.addEventListener('keydown', (event) => { if (event.key === 'Escape' && job) end('overlay_cancel', {}); });
window.addEventListener('contextmenu', (event) => event.preventDefault());

// the window says what to show: { token, mode, screen: { id, rect, scale }, file }
async function begin(payload) {
  const image = new Image();
  image.src = tauri.convertFileSrc(`file/${payload.file}`, 'scap');
  await image.decode();
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  job = { ...payload, image };
  start = null;
  isShown = true;
  draw();
  // drawn before it is shown: the screen never flashes
  requestAnimationFrame(() => tauri.invoke('overlay_ready', { token: payload.token, screenId: payload.screen.id }));
}

if (tauri) {
  import('@tauri-apps/api/event').then(({ listen }) => {
    listen('scap:overlay', (event) => {
      const payload = event.payload;
      if (payload?.kind === 'end') { job = null; start = null; isShown = false; return; }
      const mine = new URLSearchParams(window.location.search).get('screen');
      if (payload?.screen?.id === mine) begin(payload).catch(() => tauri.invoke('overlay_cancel', { token: payload.token }));
    });
    tauri.invoke('overlay_loaded', {});
  });
}
