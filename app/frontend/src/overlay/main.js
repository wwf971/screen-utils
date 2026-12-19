// The frozen screens a rectangle is chosen on (doc/scap_impl_ui.md#choosing-a-rectangle): one window over
// every screen (the rectangle holding them all), showing each screen as it was when the capture was asked
// for, where it stands. A drag chooses the rectangle, across screens as well; letting go takes it.
// Escape, or the right button, gives up.
//
// Plain script, no library: the page is there the moment a key asks for it. Two canvases of the
// desktop's own pixels (a point of the pointer is a pixel of the desktop): under, the screens, drawn once;
// over, what follows the pointer (what is outside the rectangle dimmed, the size of the rectangle beside
// it, a magnifier beside the pointer for the last pixel), drawn again at each move. What stands beside the
// pointer is kept on the screen it is on, and measured in that screen's points: a screen of another
// scaling shows it as large as its own windows are.
const tauri = window.__TAURI_INTERNALS__;
const under = document.getElementById('screen');
const over = document.getElementById('mark');
const base = under.getContext('2d', { alpha: false });
const context = over.getContext('2d');

// { token, mode, desktop: { x, y, width, height }, screenList: [{ id, rect, scale }] }; the rectangles
// of the screens are kept in the window's pixels (`place`: the desktop's corner is the window's)
let job = null;
let start = null;
let pointer = { x: 0, y: 0 };
let isShown = false;

const ratio = () => window.devicePixelRatio || 1;
// where a pointer is, in the pixels of the window (= of the desktop, from its corner), inside it
const pixelOf = (event) => ({
  x: Math.min(Math.max(Math.round(event.clientX * ratio()), 0), over.width),
  y: Math.min(Math.max(Math.round(event.clientY * ratio()), 0), over.height),
});
const rectOf = (a, b) => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) });
const isInside = (place, point) => point.x >= place.x && point.y >= place.y && point.x < place.x + place.width && point.y < place.y + place.height;

// the screen a point stands on, else the nearest one (the pointer never leaves the screens; a corner of
// a rectangle may stand between them)
function screenAt(point) {
  const list = job?.screenList ?? [];
  const found = list.find((screen) => isInside(screen.place, point));
  if (found) return found;
  const distance = (screen) => {
    const dx = Math.max(screen.place.x - point.x, 0, point.x - (screen.place.x + screen.place.width));
    const dy = Math.max(screen.place.y - point.y, 0, point.y - (screen.place.y + screen.place.height));
    return dx * dx + dy * dy;
  };
  return [...list].sort((one, other) => distance(one) - distance(other))[0];
}

// a box of a size placed at (x, y), kept inside a screen
function fit(screen, x, y, width, height) {
  const { place } = screen;
  return {
    left: Math.min(Math.max(x, place.x + 2), place.x + place.width - width - 2),
    top: Math.min(Math.max(y, place.y + 2), place.y + place.height - height - 2),
  };
}

function label(text, x, y, screen) {
  const unit = screen.scale;
  context.font = `${12 * unit}px 'Segoe UI', 'Yu Gothic UI', sans-serif`;
  const width = context.measureText(text).width + 12 * unit;
  const height = 20 * unit;
  const { left, top } = fit(screen, x, y, width, height);
  context.fillStyle = 'rgba(20,20,20,0.82)';
  context.fillRect(left, top, width, height);
  context.fillStyle = '#ffffff';
  context.textBaseline = 'middle';
  context.fillText(text, left + 6 * unit, top + height / 2 + unit / 2);
}

function magnifier() {
  const screen = screenAt(pointer);
  if (!screen) return;
  const unit = screen.scale;
  const zoom = 6;
  const cellCount = 21; // pixels of the screen shown across it
  const size = cellCount * zoom * unit;
  const gap = 22 * unit;
  const { place } = screen;
  let left = pointer.x + gap;
  let top = pointer.y + gap;
  if (left + size > place.x + place.width) left = pointer.x - gap - size;
  if (top + size + gap > place.y + place.height) top = pointer.y - gap - size - gap;
  context.save();
  context.imageSmoothingEnabled = false;
  context.fillStyle = '#000';
  context.fillRect(left, top, size, size);
  const half = (cellCount - 1) / 2;
  context.drawImage(under, pointer.x - half, pointer.y - half, cellCount, cellCount, left, top, size, size);
  // the pixel under the pointer, and the frame of the magnifier
  const cell = zoom * unit;
  context.strokeStyle = 'rgba(255,255,255,0.85)';
  context.lineWidth = 1;
  context.strokeRect(left + half * cell + 0.5, top + half * cell + 0.5, cell - 1, cell - 1);
  context.strokeStyle = 'rgba(0,0,0,0.9)';
  context.lineWidth = unit;
  context.strokeRect(left - unit / 2, top - unit / 2, size + unit, size + unit);
  context.restore();
  label(`${job.desktop.x + pointer.x}, ${job.desktop.y + pointer.y}`, left, top + size + 2 * unit, screen);
}

function draw() {
  if (!job) return;
  const { width, height } = over;
  context.clearRect(0, 0, width, height);
  const rect = start ? rectOf(start, pointer) : null;
  context.fillStyle = 'rgba(0,0,0,0.32)';
  if (rect && rect.width > 0 && rect.height > 0) {
    // everything but the rectangle is dimmed
    context.fillRect(0, 0, width, rect.y);
    context.fillRect(0, rect.y + rect.height, width, height - rect.y - rect.height);
    context.fillRect(0, rect.y, rect.x, rect.height);
    context.fillRect(rect.x + rect.width, rect.y, width - rect.x - rect.width, rect.height);
    const screen = screenAt(rect);
    const unit = screen.scale;
    context.strokeStyle = job.mode === 'record' ? '#ff3b30' : '#2b7fff';
    context.lineWidth = unit;
    context.strokeRect(rect.x - unit / 2, rect.y - unit / 2, rect.width + unit, rect.height + unit);
    label(`${rect.width} x ${rect.height}`, rect.x, rect.y - 24 * unit < screen.place.y ? rect.y + 4 * unit : rect.y - 24 * unit, screen);
  } else {
    context.fillRect(0, 0, width, height);
    // the lines through the pointer, across every screen
    context.strokeStyle = 'rgba(255,255,255,0.75)';
    context.lineWidth = 1;
    context.beginPath();
    context.moveTo(pointer.x + 0.5, 0);
    context.lineTo(pointer.x + 0.5, height);
    context.moveTo(0, pointer.y + 0.5);
    context.lineTo(width, pointer.y + 0.5);
    context.stroke();
  }
  magnifier();
}

let isDrawAsked = false;
function drawAsk() {
  if (isDrawAsked) return;
  isDrawAsked = true;
  requestAnimationFrame(() => { isDrawAsked = false; if (isShown) draw(); });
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
  // the pointer stays this window's while the button is held, wherever it goes
  over.setPointerCapture?.(event.pointerId);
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
  // the rectangle in the pixels of the desktop
  end('overlay_done', { rect: { ...rect, x: job.desktop.x + rect.x, y: job.desktop.y + rect.y } });
});
window.addEventListener('keydown', (event) => { if (event.key === 'Escape' && job) end('overlay_cancel', {}); });
window.addEventListener('contextmenu', (event) => event.preventDefault());

function imageLoad(file) {
  const image = new Image();
  image.src = tauri.convertFileSrc(`file/${file}`, 'scap');
  return image.decode().then(() => image);
}

// the window says what to show: { token, mode, desktop, screenList: [{ id, rect, scale, file }] }
async function begin(payload) {
  const { desktop } = payload;
  const imageList = await Promise.all(payload.screenList.map((screen) => imageLoad(screen.file)));
  for (const canvas of [under, over]) {
    canvas.width = desktop.width;
    canvas.height = desktop.height;
  }
  const screenList = payload.screenList.map((screen) => ({
    ...screen, scale: screen.scale > 0 ? screen.scale : 1,
    place: { x: screen.rect.x - desktop.x, y: screen.rect.y - desktop.y, width: screen.rect.width, height: screen.rect.height },
  }));
  // what no screen covers stays black
  base.fillStyle = '#000';
  base.fillRect(0, 0, desktop.width, desktop.height);
  base.imageSmoothingEnabled = false;
  screenList.forEach((screen, index) => base.drawImage(imageList[index], screen.place.x, screen.place.y));
  job = { ...payload, screenList };
  start = null;
  isShown = true;
  draw();
  // drawn before it is shown: the screen never flashes
  requestAnimationFrame(() => tauri.invoke('overlay_ready', { token: payload.token }));
}

if (tauri) {
  import('@tauri-apps/api/event').then(({ listen }) => {
    listen('scap:overlay', (event) => {
      const payload = event.payload;
      if (payload?.kind === 'end') { job = null; start = null; isShown = false; return; }
      if (payload?.token) begin(payload).catch(() => tauri.invoke('overlay_cancel', { token: payload.token }));
    });
    tauri.invoke('overlay_loaded', {});
  });
}
