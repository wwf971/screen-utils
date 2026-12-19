// Shapes on the clipboard (doc/scap_impl_ui.md#shapes-copied): what is drawn over one image, copied and
// pasted onto the same image or another, in this window or another one of the app. Pure.
//
//   { format: "screen-capture.shapes", formatVersion: 1, source: { width, height }, shapeList }
//
// written as a text (JSON) on the system's clipboard, so a copy outlives the tab, and a paste reads
// whatever was copied last, a picture of another program included. What is read is checked shape by
// shape: a clipboard is written by anyone.
import { FILL_KIND_LIST, MOSAIC_SIZE, rectNormal, shapeBounds, shapeMove, SHAPE_KIND_LIST, TEXT_STYLE_LIST } from './shape.js';

export const CLIP_FORMAT = 'screen-capture.shapes';
// a paste over the very shapes it was copied from steps this far down and right, as often as it is pasted
const STEP = 16;

const isNumber = (value) => typeof value === 'number' && Number.isFinite(value);
const isText = (value) => typeof value === 'string';

// a shape read from the clipboard as the app draws it, or null: what it does not know of it is dropped
function shapeOfClip(said) {
  if (!said || typeof said !== 'object' || !SHAPE_KIND_LIST.includes(said.kind) || !isText(said.color)) return null;
  const base = { id: isText(said.id) ? said.id : '', kind: said.kind, color: said.color,
    // the fill of an area, the blocks of a mosaic
    ...(FILL_KIND_LIST.includes(said.kind) && isText(said.fill) ? { fill: said.fill } : {}),
    ...(isNumber(said.mosaicSize) ? { mosaicSize: Math.round(Math.min(MOSAIC_SIZE.max, Math.max(MOSAIC_SIZE.min, said.mosaicSize))) } : {}) };
  if (said.kind === 'text') {
    if (!isText(said.text) || ![said.x, said.y, said.size].every(isNumber)) return null;
    return { ...base, x: said.x, y: said.y, text: said.text, size: said.size,
      ...(TEXT_STYLE_LIST.includes(said.textStyle) ? { textStyle: said.textStyle } : {}), ...(isText(said.lang) ? { lang: said.lang } : {}),
      ...(isNumber(said.w) && said.w > 0 ? { w: said.w } : {}) };
  }
  if (!isNumber(said.width)) return null;
  if (said.kind === 'line' || said.kind === 'arrow') {
    return [said.x1, said.y1, said.x2, said.y2].every(isNumber) ? { ...base, x1: said.x1, y1: said.y1, x2: said.x2, y2: said.y2, width: said.width } : null;
  }
  if (said.kind === 'pen' || said.kind === 'lasso') {
    const pointList = Array.isArray(said.pointList) ? said.pointList.filter((point) => Array.isArray(point) && isNumber(point[0]) && isNumber(point[1])).map(([x, y]) => [x, y]) : [];
    const isClosed = said.kind === 'lasso' && said.isClosed === true && pointList.length > 2;
    return pointList.length > 1 ? { ...base, pointList, width: said.width, ...(said.isSmooth === true ? { isSmooth: true } : {}), ...(said.kind === 'lasso' ? { isClosed } : {}) } : null;
  }
  return [said.x, said.y, said.w, said.h].every(isNumber) ? { ...base, ...rectNormal(said), width: said.width } : null;
}

// the text put on the clipboard for shapes copied from an image of a size
export function clipText(shapeList, source) {
  return JSON.stringify({ format: CLIP_FORMAT, formatVersion: 1, source: { width: source.width, height: source.height }, shapeList });
}

// the shapes of a text of the clipboard: { shapeList } when it holds shapes copied by the app, else null
export function clipRead(text) {
  if (!isText(text) || !text.trimStart().startsWith('{') || !text.includes(CLIP_FORMAT)) return null;
  let said;
  try {
    said = JSON.parse(text);
  } catch {
    return null;
  }
  if (said?.format !== CLIP_FORMAT || !Array.isArray(said.shapeList)) return null;
  const shapeList = said.shapeList.map(shapeOfClip).filter(Boolean);
  return shapeList.length ? { shapeList } : null;
}

// the rectangle holding shapes
function boundsOf(shapeList) {
  const boxList = shapeList.map(shapeBounds);
  const x = Math.min(...boxList.map((box) => box.x));
  const y = Math.min(...boxList.map((box) => box.y));
  return { x, y, w: Math.max(...boxList.map((box) => box.x + box.w)) - x, h: Math.max(...boxList.map((box) => box.y + box.h)) - y };
}

// two shapes alike but for their ids, whatever the order of their keys
const textOf = (shape) => JSON.stringify(Object.keys(shape).filter((key) => key !== 'id').sort().map((key) => [key, shape[key]]));
const sameShape = (one, other) => textOf(one) === textOf(other);

// Shapes pasted onto an image of a size that holds shapes already: new ids; where they were when
// copied, unless the very same shapes stand there (a paste onto the image they came from), then a step
// down and right for each paste; moved inside the image as a whole where they stand out of it.
export function clipPlace(shapeList, pastedList, width, height, idNew) {
  if (!pastedList.length) return [];
  let step = 0;
  while (step < 50 && pastedList.every((pasted) => shapeList.some((one) => sameShape(one, shapeMove(pasted, step * STEP, step * STEP))))) step += 1;
  let placed = pastedList.map((pasted) => shapeMove(pasted, step * STEP, step * STEP));
  const box = boundsOf(placed);
  const dx = box.x + box.w > width ? Math.max(width - box.w, 0) - box.x : box.x < 0 ? -box.x : 0;
  const dy = box.y + box.h > height ? Math.max(height - box.h, 0) - box.y : box.y < 0 ? -box.y : 0;
  if (dx || dy) placed = placed.map((shape) => shapeMove(shape, dx, dy));
  return placed.map((shape) => ({ ...shape, id: idNew() }));
}
