// The candidates of the compress mode made (doc/scap_impl_ui.md#compressed): from the picture as it is
// seen (its image with what is drawn over it), at a scale, then encoded. JPEG and WebP by the page's own
// encoder (the browser's: the bytes looked at are the bytes saved), a PNG of fewer colors by the core
// (image/encode). One at a time, those asked for first before the others; each kept once made.
import { callBytes } from './api.js';
import { candidateKeyOf, MIME_BY_METHOD, sizeScaledOf } from './compress.js';
import { t } from './i18n.js';

const blobOf = (canvas, type, quality) => new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error(t('The picture could not be made.')))), type, quality));
const bytesOfBase64 = (text) => Uint8Array.from(atob(text), (character) => character.charCodeAt(0));

// The maker of one picture (a PNG Blob): ask(candidate, { isFirst }) answers a promise of
// { key, method, level, scale, blob, url, size, width, height, colorCount? }; dispose() lets go of every
// picture made
export function compressMakerOf(picture) {
  let bitmap = null;
  const canvasByScale = new Map();
  const promiseByKey = new Map();
  const urlList = [];
  const pendingList = [];
  let isWorking = false;
  let isGone = false;

  async function canvasOf(scale) {
    if (canvasByScale.has(scale)) return canvasByScale.get(scale);
    bitmap ??= await createImageBitmap(picture);
    const { width, height } = sizeScaledOf(bitmap.width, bitmap.height, scale);
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    // made smaller by the browser's best filter: the letters as legible as so few pixels let them be
    context.imageSmoothingEnabled = true;
    context.imageSmoothingQuality = 'high';
    context.drawImage(bitmap, 0, 0, width, height);
    canvasByScale.set(scale, canvas);
    return canvas;
  }

  async function make(candidate) {
    const { method, level, scale } = candidate;
    const canvas = await canvasOf(scale);
    let blob;
    let colorCount;
    if (method === 'png') {
      const answer = await callBytes('image/encode', { format: 'png', colorCount: level }, await blobOf(canvas, 'image/png'));
      blob = new Blob([bytesOfBase64(answer.base64)], { type: 'image/png' });
      colorCount = answer.colorCount;
    } else {
      blob = await blobOf(canvas, MIME_BY_METHOD[method], level / 100);
      // a browser that cannot write the format writes a PNG instead: no candidate of it
      if (blob.type !== MIME_BY_METHOD[method]) throw new Error(t('This browser does not make {format} files.', { format: method.toUpperCase() }));
    }
    const url = URL.createObjectURL(blob);
    urlList.push(url);
    return { key: candidateKeyOf(candidate), method, level, scale, blob, url, size: blob.size, width: canvas.width, height: canvas.height, colorCount };
  }

  async function work() {
    if (isWorking) return;
    isWorking = true;
    while (pendingList.length && !isGone) {
      const task = pendingList.shift();
      try {
        task.resolve(await make(task.candidate));
      } catch (error) {
        task.reject(error);
      }
    }
    isWorking = false;
  }

  function ask(candidate, { isFirst = false } = {}) {
    const key = candidateKeyOf(candidate);
    const pending = pendingList.find((task) => task.key === key);
    // asked again first: it goes to the front
    if (pending && isFirst) {
      pendingList.splice(pendingList.indexOf(pending), 1);
      pendingList.unshift(pending);
    }
    if (!promiseByKey.has(key)) {
      const promise = new Promise((resolve, reject) => {
        const task = { key, candidate, resolve, reject };
        if (isFirst) pendingList.unshift(task);
        else pendingList.push(task);
      });
      promiseByKey.set(key, promise);
      work();
    }
    return promiseByKey.get(key);
  }

  function dispose() {
    isGone = true;
    pendingList.length = 0;
    urlList.forEach((url) => URL.revokeObjectURL(url));
    bitmap?.close?.();
  }

  return { ask, dispose };
}
