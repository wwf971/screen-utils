// The eraser (doc/scap_impl_ui.md#the-eraser): what is left of the shapes drawn over an image after the
// eraser went from one place to the next. Pure, and made to be called at every move of the pointer.
//
//   eraseStep(shapeList, from, to, { size, mode, idNew })  →  { shapeList, isWholePassed }
//
// What the eraser covers between two places is a capsule: every point no farther than its radius from
// the way it went, so a fast pointer leaves no gap between two moves. Two modes:
//
//   shape   a shape the eraser touches is removed whole
//   part    a line is cut where the eraser passes: what is left of it are shapes of their own
//             pen               → pens
//             line              → lines
//             arrow             → lines, and an arrow for the rest that still holds the head
//             rect, ellipse     → pens (their outline, no longer closed)
//             lasso             → pens (open: its line; closed: its outline, no longer closed)
//             text, highlight, a filled area (a rectangle, an ellipse, a closed lasso showing its fill)
//                               not lines: left as they are (isWholePassed says the eraser passed one)
//
// A line is cut across its whole width wherever the eraser touches it: its middle line is cut where it
// comes nearer to the way of the eraser than the radius and half its own width, so the round end of
// what is left touches the eraser's edge and never reaches into what was erased.
//
// A list no shape of which was touched is answered as it is (the same array), and a shape not touched
// is the same object in the list answered: who draws the list sees what changed by comparing them.
import { arrowHead, rectNormal, shapeBounds, shapeFillShown } from './shape.js';

const TINY = 1e-9;
// how near an end of a line a cut counts as that end
const T_EDGE = 1e-6;
const round = (value) => Math.round(value * 100) / 100;

// ---- the eraser between two places ---------------------------------------------------------------

function capsuleMake(from, to) {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const length = Math.hypot(dx, dy);
  return { ax: from.x, ay: from.y, bx: to.x, by: to.y, length, ux: length > TINY ? dx / length : 1, uy: length > TINY ? dy / length : 0 };
}

// the part of the line from p, going (dx, dy), that lies in a circle: [t0, t1] within 0..1, or null
function spanInCircle(px, py, dx, dy, cx, cy, r) {
  const fx = px - cx;
  const fy = py - cy;
  const a = dx * dx + dy * dy;
  const c = fx * fx + fy * fy - r * r;
  if (a < TINY) return c <= 0 ? [0, 1] : null;
  const b = 2 * (fx * dx + fy * dy);
  const inside = b * b - 4 * a * c;
  if (inside < 0) return null;
  const root = Math.sqrt(inside);
  const t0 = Math.max(0, (-b - root) / (2 * a));
  const t1 = Math.min(1, (-b + root) / (2 * a));
  return t0 <= t1 ? [t0, t1] : null;
}

// the part of the line p → q no farther than r from the way of the eraser: [t0, t1] within 0..1, or
// null. A capsule is convex, so the part is one stretch: the hull of the parts in its two round ends
// and in the band between them.
function spanInCapsule(px, py, qx, qy, capsule, r) {
  const dx = qx - px;
  const dy = qy - py;
  let low = 2;
  let high = -1;
  const first = spanInCircle(px, py, dx, dy, capsule.ax, capsule.ay, r);
  if (first) { low = first[0]; high = first[1]; }
  if (capsule.length > TINY) {
    const second = spanInCircle(px, py, dx, dy, capsule.bx, capsule.by, r);
    if (second) { low = Math.min(low, second[0]); high = Math.max(high, second[1]); }
    // the band: along the way from 0 to its length, across it from -r to r
    const along = (px - capsule.ax) * capsule.ux + (py - capsule.ay) * capsule.uy;
    const alongStep = dx * capsule.ux + dy * capsule.uy;
    const across = (py - capsule.ay) * capsule.ux - (px - capsule.ax) * capsule.uy;
    const acrossStep = dy * capsule.ux - dx * capsule.uy;
    let t0 = 0;
    let t1 = 1;
    for (const [start, step, least, most] of [[along, alongStep, 0, capsule.length], [across, acrossStep, -r, r]]) {
      if (Math.abs(step) < TINY) {
        if (start < least || start > most) { t0 = 2; break; }
      } else {
        const one = (least - start) / step;
        const other = (most - start) / step;
        t0 = Math.max(t0, Math.min(one, other));
        t1 = Math.min(t1, Math.max(one, other));
      }
    }
    if (t0 <= t1) { low = Math.min(low, t0); high = Math.max(high, t1); }
  }
  return high >= low ? [low, high] : null;
}

// ---- a line cut ----------------------------------------------------------------------------------

// What is left of a line of points outside the eraser: null when it was not touched, else its pieces in
// their order, [{ pointList, isStart, isEnd }] (isStart: the piece begins where the line began; isEnd:
// it ends where the line ended). isOnly: nothing is gathered, the answer says only whether it was touched.
function polylineCut(pointList, capsule, r, isOnly = false) {
  const x0 = Math.min(capsule.ax, capsule.bx) - r;
  const x1 = Math.max(capsule.ax, capsule.bx) + r;
  const y0 = Math.min(capsule.ay, capsule.by) - r;
  const y1 = Math.max(capsule.ay, capsule.by) + r;
  const pieceList = [];
  let now = null;
  let isNowStart = false;
  let isTouched = false;
  for (let index = 0; index < pointList.length - 1; index += 1) {
    const p = pointList[index];
    const q = pointList[index + 1];
    // a stretch wholly at one side of the eraser is not looked at closer
    const isFar = (p[0] < x0 && q[0] < x0) || (p[0] > x1 && q[0] > x1) || (p[1] < y0 && q[1] < y0) || (p[1] > y1 && q[1] > y1);
    const span = isFar ? null : spanInCapsule(p[0], p[1], q[0], q[1], capsule, r);
    if (!span) {
      if (isOnly) continue;
      if (!now) { now = [p]; isNowStart = index === 0; }
      now.push(q);
      continue;
    }
    if (isOnly) return true;
    isTouched = true;
    const at = (t) => [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
    if (span[0] > T_EDGE) {
      if (!now) { now = [p]; isNowStart = index === 0; }
      now.push(at(span[0]));
    }
    if (now) pieceList.push({ pointList: now, isStart: isNowStart, isEnd: false });
    now = null;
    if (span[1] < 1 - T_EDGE) { now = [at(span[1]), q]; isNowStart = false; }
  }
  if (isOnly) return false;
  if (!isTouched) return null;
  if (now) pieceList.push({ pointList: now, isStart: isNowStart, isEnd: true });
  return pieceList;
}

// the same for a closed line (its first point said again at its end): a piece going over where the
// line was closed is one piece
function ringCut(ring, capsule, r) {
  const pieceList = polylineCut(ring, capsule, r);
  if (!pieceList || pieceList.length < 2) return pieceList;
  const last = pieceList[pieceList.length - 1];
  if (pieceList[0].isStart && last.isEnd) {
    pieceList.pop();
    pieceList[0] = { pointList: [...last.pointList, ...pieceList[0].pointList.slice(1)], isStart: false, isEnd: false };
  }
  return pieceList;
}

function lengthOf(pointList) {
  let length = 0;
  for (let index = 1; index < pointList.length; index += 1) length += Math.hypot(pointList[index][0] - pointList[index - 1][0], pointList[index][1] - pointList[index - 1][1]);
  return length;
}

// whether an area of corners (a rectangle, the head of an arrow) is touched by the eraser
function polygonTouches(cornerList, capsule, r) {
  let isInside = false;
  for (let index = 0, before = cornerList.length - 1; index < cornerList.length; before = index, index += 1) {
    const [x1, y1] = cornerList[index];
    const [x2, y2] = cornerList[before];
    if (spanInCapsule(x1, y1, x2, y2, capsule, r)) return true;
    if ((y1 > capsule.ay) !== (y2 > capsule.ay) && capsule.ax < ((x2 - x1) * (capsule.ay - y1)) / (y2 - y1) + x1) isInside = !isInside;
  }
  return isInside;
}

// ---- the outline of a shape ----------------------------------------------------------------------

const cornerListOf = ({ x, y, w, h }) => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];

// the outline of a rectangle, an ellipse or a closed lasso as a closed line. An ellipse in as many
// straight stretches as keep them within a tenth of a pixel of it.
function ringOf(shape) {
  if (shape.kind === 'lasso') return [...shape.pointList, shape.pointList[0]];
  const { x, y, w, h } = rectNormal(shape);
  if (shape.kind === 'rect') return [...cornerListOf({ x, y, w, h }), [x, y]];
  const rx = w / 2;
  const ry = h / 2;
  const count = Math.min(720, Math.max(16, Math.ceil(Math.PI / Math.acos(Math.max(0, 1 - 0.1 / Math.max(rx, ry, 1))))));
  const ring = [];
  for (let index = 0; index < count; index += 1) {
    const angle = (index / count) * Math.PI * 2;
    ring.push([x + rx + Math.cos(angle) * rx, y + ry + Math.sin(angle) * ry]);
  }
  ring.push(ring[0]);
  return ring;
}

// the line of an arrow up to where its head begins (null: the arrow is no longer than its head), and its head
function arrowPartOf(shape) {
  const head = arrowHead(shape);
  const length = Math.hypot(shape.x2 - shape.x1, shape.y2 - shape.y1);
  const headLength = Math.hypot(head.tip[0] - head.base[0], head.tip[1] - head.base[1]);
  return { head, cornerList: [head.tip, head.left, head.right], shaft: length > headLength ? [[shape.x1, shape.y1], head.base] : null };
}

// the rectangle holding everything a shape draws: its bounds, its line's width, the head of an arrow.
// Kept by the shape: a shape is never changed in place.
const inkBoxByShape = new WeakMap();
function inkBoxOf(shape) {
  let box = inkBoxByShape.get(shape);
  if (!box) {
    const { x, y, w, h } = shapeBounds(shape);
    const around = shape.kind === 'text' || shape.kind === 'highlight' ? 0 : (shape.width ?? 1) / 2 + (shape.kind === 'arrow' ? Math.max(14, (shape.width ?? 1) * 5) : 0);
    box = { x0: x - around, y0: y - around, x1: x + w + around, y1: y + h + around };
    inkBoxByShape.set(shape, box);
  }
  return box;
}

// ---- a shape erased ------------------------------------------------------------------------------

// a shape that is no line to cut: a text, a highlighted area, an area showing its fill
const isArea = (shape) => shape.kind === 'text' || shape.kind === 'highlight' || shapeFillShown(shape);

// whether the eraser touches what a shape draws
function shapeTouches(shape, capsule, radius) {
  const reach = radius + (shape.width ?? 1) / 2;
  // a filled area: anywhere inside it, or its line
  if (shapeFillShown(shape)) return polygonTouches(ringOf(shape).slice(0, -1), capsule, radius) || polylineCut(ringOf(shape), capsule, reach, true);
  if (shape.kind === 'pen' || (shape.kind === 'lasso' && !shape.isClosed)) return polylineCut(shape.pointList, capsule, reach, true);
  if (shape.kind === 'lasso') return polylineCut(ringOf(shape), capsule, reach, true);
  if (shape.kind === 'line') return polylineCut([[shape.x1, shape.y1], [shape.x2, shape.y2]], capsule, reach, true);
  if (shape.kind === 'rect' || shape.kind === 'ellipse') return polylineCut(ringOf(shape), capsule, reach, true);
  if (shape.kind === 'arrow') {
    const { cornerList, shaft } = arrowPartOf(shape);
    return polygonTouches(cornerList, capsule, radius + 0.5) || Boolean(shaft && polylineCut(shaft, capsule, reach, true));
  }
  // a text, a highlighted area: the rectangle holding it
  return polygonTouches(cornerListOf(shapeBounds(shape)), capsule, radius);
}

// What is left of a shape made of a line after the eraser passed: null when it was not touched, else
// the shapes left (none: nothing of it is). A rest shorter than its line is thick is not kept.
function shapeCut(shape, capsule, radius, idNew) {
  const width = shape.width ?? 1;
  const reach = radius + width / 2;
  const isWorth = (pointList) => lengthOf(pointList) >= Math.max(1, width);
  // what is left of a pen drawn by hand is drawn as it was, a curve
  const pen = (pointList) => ({ kind: 'pen', pointList: pointList.map(([x, y]) => [round(x), round(y)]), color: shape.color, width: shape.width, ...(shape.isSmooth ? { isSmooth: true } : {}), ...(shape.mosaicSize !== undefined ? { mosaicSize: shape.mosaicSize } : {}) });
  const line = (pointList) => {
    const [from, to] = [pointList[0], pointList[pointList.length - 1]];
    return { kind: 'line', x1: round(from[0]), y1: round(from[1]), x2: round(to[0]), y2: round(to[1]), color: shape.color, width: shape.width, ...(shape.mosaicSize !== undefined ? { mosaicSize: shape.mosaicSize } : {}) };
  };
  let restList = null;
  if (shape.kind === 'pen') {
    restList = polylineCut(shape.pointList, capsule, reach)?.filter((piece) => isWorth(piece.pointList)).map((piece) => pen(piece.pointList));
  } else if (shape.kind === 'line') {
    restList = polylineCut([[shape.x1, shape.y1], [shape.x2, shape.y2]], capsule, reach)?.filter((piece) => isWorth(piece.pointList)).map((piece) => line(piece.pointList));
  } else if (shape.kind === 'lasso' && !shape.isClosed) {
    restList = polylineCut(shape.pointList, capsule, reach)?.filter((piece) => isWorth(piece.pointList)).map((piece) => pen(piece.pointList));
  } else if (shape.kind === 'rect' || shape.kind === 'ellipse' || shape.kind === 'lasso') {
    restList = ringCut(ringOf(shape), capsule, reach)?.filter((piece) => isWorth(piece.pointList)).map((piece) => pen(piece.pointList));
  } else if (shape.kind === 'arrow') {
    // the head is one thing: touched, it is gone, and what is left of the arrow are lines; not touched,
    // it stays an arrow with the rest of the line that still reaches it (with none: the head alone)
    const { head, cornerList, shaft } = arrowPartOf(shape);
    const isHeadHit = polygonTouches(cornerList, capsule, radius + 0.5);
    const cut = shaft ? polylineCut(shaft, capsule, reach) : null;
    if (!isHeadHit && !cut) return null;
    restList = [];
    let isHeadHeld = false;
    for (const piece of cut ?? (shaft ? [{ pointList: shaft, isEnd: true }] : [])) {
      if (piece.isEnd && !isHeadHit) {
        restList.push({ ...shape, x1: round(piece.pointList[0][0]), y1: round(piece.pointList[0][1]) });
        isHeadHeld = true;
      } else if (isWorth(piece.pointList)) restList.push(line(piece.pointList));
    }
    if (!isHeadHit && !isHeadHeld) restList.push({ ...shape, x1: round(head.base[0]), y1: round(head.base[1]) });
  }
  if (!restList) return null;
  // the first rest goes on being the shape it was cut from: it keeps its id
  return restList.map((rest, index) => ({ ...rest, id: index === 0 ? shape.id : idNew() }));
}

// The shapes after the eraser, of a size (its diameter, in the pixels of the image), went from one
// place to another ({ x, y }; the same place: a press). isWholePassed: in the mode part, the eraser
// passed over a text, a highlighted area or a filled area, which it leaves as it is.
export function eraseStep(shapeList, from, to, { size, mode, idNew }) {
  const capsule = capsuleMake(from, to);
  const radius = size / 2;
  const x0 = Math.min(capsule.ax, capsule.bx) - radius;
  const x1 = Math.max(capsule.ax, capsule.bx) + radius;
  const y0 = Math.min(capsule.ay, capsule.by) - radius;
  const y1 = Math.max(capsule.ay, capsule.by) + radius;
  let changed = null;
  let isWholePassed = false;
  for (let index = 0; index < shapeList.length; index += 1) {
    const shape = shapeList[index];
    const box = inkBoxOf(shape);
    let restList = null;
    if (box.x0 <= x1 && box.x1 >= x0 && box.y0 <= y1 && box.y1 >= y0) {
      if (mode === 'shape') restList = shapeTouches(shape, capsule, radius) ? [] : null;
      else if (isArea(shape)) isWholePassed = isWholePassed || shapeTouches(shape, capsule, radius);
      else restList = shapeCut(shape, capsule, radius, idNew);
    }
    if (restList) {
      if (!changed) changed = shapeList.slice(0, index);
      changed.push(...restList);
    } else if (changed) changed.push(shape);
  }
  return { shapeList: changed ?? shapeList, isWholePassed };
}
