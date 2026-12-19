// The blocks of a mosaic (doc/scap_impl_ui.md#fills-and-mosaics): the image of a capture made coarse, each
// block of `size` x `size` pixels the average of the pixels it holds, counted from the top left corner of
// the image (the blocks of two mosaics of one size stand on one grid). A shape painted with a mosaic
// shows these blocks where it lies (shape.js: mosaicDefs), on the page and in the picture saved alike.
//
//   mosaicPixels(rgba, width, height, size)   pure: { width, height, rgba }, one pixel a block
//   mosaicOf(image, size)                     the page: { url, width, height } (a PNG of one pixel a
//                                             block), kept for each image and size

// the blocks of pixels (RGBA, rows from the top): one pixel a block, the average of what it holds; a
// block at the right or bottom edge holds what is left of the image
export function mosaicPixels(rgba, width, height, size) {
  const columnCount = Math.ceil(width / size);
  const rowCount = Math.ceil(height / size);
  const sum = new Float64Array(columnCount * rowCount * 4);
  const count = new Uint32Array(columnCount * rowCount);
  for (let y = 0; y < height; y += 1) {
    const row = Math.floor(y / size) * columnCount;
    let at = y * width * 4;
    for (let x = 0; x < width; x += 1, at += 4) {
      const cell = row + Math.floor(x / size);
      const to = cell * 4;
      sum[to] += rgba[at];
      sum[to + 1] += rgba[at + 1];
      sum[to + 2] += rgba[at + 2];
      sum[to + 3] += rgba[at + 3];
      count[cell] += 1;
    }
  }
  const out = new Uint8ClampedArray(columnCount * rowCount * 4);
  for (let cell = 0; cell < count.length; cell += 1) {
    for (let channel = 0; channel < 4; channel += 1) out[cell * 4 + channel] = Math.round(sum[cell * 4 + channel] / count[cell]);
  }
  return { width: columnCount, height: rowCount, rgba: out };
}

const mosaicByKey = new Map();

// The mosaic of an image (an <img> loaded, of the capture's own URL, read by a canvas) in blocks of a
// size: { url, width, height }. Made once for each image and size; what was made for an image no longer
// shown is let go when another is asked for.
export function mosaicOf(image, size) {
  const key = `${image.src}|${size}`;
  const kept = mosaicByKey.get(key);
  if (kept) return kept;
  const { naturalWidth: width, naturalHeight: height } = image;
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.drawImage(image, 0, 0);
  const blocks = mosaicPixels(context.getImageData(0, 0, width, height).data, width, height, size);
  const small = document.createElement('canvas');
  small.width = blocks.width;
  small.height = blocks.height;
  small.getContext('2d').putImageData(new ImageData(blocks.rgba, blocks.width, blocks.height), 0, 0);
  const made = { url: small.toDataURL('image/png'), width: blocks.width, height: blocks.height };
  for (const other of mosaicByKey.keys()) if (!other.startsWith(`${image.src}|`)) mosaicByKey.delete(other);
  mosaicByKey.set(key, made);
  return made;
}
