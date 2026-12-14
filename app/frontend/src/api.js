// The apis of the core, called by their names (doc/scap_impl.md#the-apis), and what a page asks of the
// window it is in: a command of the whole app run, a file or a folder chosen through the system's
// dialogs, a file shown in the file manager, what the window tells the page.
//
// In a window (Tauri) an api goes through one command of the window, api_call (api_call_bytes when
// bytes go with it), and a file of the core is read by the window's own address (scap:). In a browser
// (a page developed, or looked at by a test) both go over http to `scap serve`
// (?backend=http://127.0.0.1:45430), and nothing of the system is asked.
const tauri = typeof window !== 'undefined' && window.__TAURI_INTERNALS__ ? window.__TAURI_INTERNALS__ : null;
export const isWindow = Boolean(tauri);
const backend = new URLSearchParams(typeof window !== 'undefined' ? window.location.search : '').get('backend') ?? 'http://127.0.0.1:45430';

// what an api refused: its message, and the code of the refusal
export class ApiError extends Error {
  constructor(message, code) {
    super(message);
    this.code = code;
  }
}

function answerData(name, answer) {
  if (!answer || answer.code !== 0) throw new ApiError(answer?.message || `the api ${name} refused`, answer?.code ?? -5);
  return answer.data;
}

export async function call(name, param = {}) {
  if (tauri) return answerData(name, await tauri.invoke('api_call', { name, param }));
  const response = await fetch(`${backend}/api`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name, param }) });
  return answerData(name, await response.json());
}

// an api called with bytes beside its value (an image handed in): a Blob, an ArrayBuffer or a Uint8Array
export async function callBytes(name, param, bytes) {
  const buffer = bytes instanceof Blob ? new Uint8Array(await bytes.arrayBuffer()) : bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : bytes;
  if (tauri) {
    return answerData(name, await tauri.invoke('api_call_bytes', buffer, { headers: { 'x-scap-name': name, 'x-scap-param': encodeURIComponent(JSON.stringify(param ?? {})) } }));
  }
  const response = await fetch(`${backend}/api-bytes?name=${encodeURIComponent(name)}&param=${encodeURIComponent(JSON.stringify(param ?? {}))}`, { method: 'POST', body: buffer });
  return answerData(name, await response.json());
}

// the address a file of the core is read at (capture/{id}/{version}, frozen/{token}/{screen}.bmp, record/{id})
export function fileUrl(place) {
  if (tauri) return tauri.convertFileSrc(`file/${place}`, 'scap');
  return `${backend}/file/${place.split('/').map(encodeURIComponent).join('/')}`;
}

// a command of the window (Tauri) by its name
export async function windowInvoke(command, param = {}) {
  if (!tauri) return null;
  return tauri.invoke(command, param);
}

// what the window tells the page (scap:session, scap:command, scap:record, scap:notice); answers what stops the listening
export async function windowListen(name, tell) {
  // in a browser no window tells the page anything: the same events come as events of the page
  // (window.dispatchEvent(new CustomEvent('scap:drop', { detail }))), for a stand-in and the tests
  if (!tauri) {
    const listener = (event) => tell(event.detail);
    window.addEventListener(name, listener);
    return () => window.removeEventListener(name, listener);
  }
  const { listen } = await import('@tauri-apps/api/event');
  return listen(name, (event) => tell(event.payload));
}

// a text put on the system's clipboard (the shapes copied), and the text it holds ('' when none)
export async function clipboardTextSet(text) {
  if (tauri) {
    await callBytes('shell/clipboard/copyText', {}, new TextEncoder().encode(text));
    return;
  }
  await navigator.clipboard.writeText(text);
}

export async function clipboardTextGet() {
  try {
    if (tauri) return (await call('shell/clipboard/text')).text ?? '';
    return await navigator.clipboard.readText();
  } catch {
    return '';
  }
}

// a path typed where the system has no dialog to choose it with (a browser: the page developed)
const pathTyped = (title, value = '') => {
  const typed = window.prompt(title, value);
  return typed && typed.trim() ? typed.trim() : null;
};

export async function filePick({ title, extensionList, name }) {
  if (!tauri) return pathTyped(title);
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({ title, multiple: false, directory: false, filters: [{ name, extensions: extensionList }] });
  return typeof picked === 'string' ? picked : null;
}

export async function folderPick({ title } = {}) {
  if (!tauri) return pathTyped(title ?? 'Folder');
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({ title, multiple: false, directory: true, recursive: false, canCreateDirectories: true });
  return typeof picked === 'string' ? picked : null;
}

// where a file is written, chosen by the person: its whole path, or null
export async function savePick({ title, defaultPath, filterList }) {
  if (!tauri) return pathTyped(title, defaultPath);
  const { save } = await import('@tauri-apps/plugin-dialog');
  return (await save({ title, defaultPath, filters: filterList })) ?? null;
}

// a file shown where it lies, in the file manager
export async function pathReveal(path) {
  if (!tauri) return false;
  const { revealItemInDir } = await import('@tauri-apps/plugin-opener');
  await revealItemInDir(path);
  return true;
}

// a file opened by the program the system opens it with
export async function pathOpen(path) {
  if (!tauri) return false;
  const { openPath } = await import('@tauri-apps/plugin-opener');
  await openPath(path);
  return true;
}

export async function windowTitleSet(title) {
  if (!tauri) {
    document.title = title;
    return;
  }
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().setTitle(title);
}
