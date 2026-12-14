// What is drawn over a capture (doc/scap_impl_ui.md#what-is-drawn-over-an-image): shapes, in the pixels
// of the image, kept with the capture as they are (annotationList) until they are made part of it.
// Pure: a shape, the SVG that draws it, where it is, a shape moved or scaled.
//
//   rect | ellipse | highlight   { id, kind, x, y, w, h, color, width }     (w, h may be negative while drawn)
//   line | arrow                 { id, kind, x1, y1, x2, y2, color, width }
//   pen                          { id, kind, pointList: [[x, y], …], color, width, isSmooth? }
//                                isSmooth: drawn by hand, a curve through its points (pathOf); without it
//                                straight stretches (what is left of a rectangle or an ellipse the eraser cut)
//   text                         { id, kind, x, y, text, color, size, textStyle?, lang?, w? }   (x, y: its top left)
//                                textStyle: outline (the default: a white edge and a shadow, read over
//                                any picture) | plain; lang: the language of its words, which names its fonts;
//                                w: the width its lines are broken at (its box made narrower or wider),
//                                else each line as long as it is typed
//
// One function draws a shape for the page and for the picture that is saved (shapeSvg): what is seen is
// what is written. The fonts are the system's, named here: a picture made of SVG loads no font of a page.
// A text is measured by the page's own measure (textMeasureSet: the fonts as they are drawn), else by an
// estimate (a test, without a page): where its lines break is the same on the page and in the picture.
import { CJK_FONT_BY_LANGUAGE, cjkLanguageOf } from '@wwf971/react-comp-misc/mui/font-cjk.js';

export const SHAPE_KIND_LIST = ['rect', 'ellipse', 'line', 'arrow', 'pen', 'highlight', 'text'];
// the id of a shape made now
export const shapeIdNew = () => `s${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
export const TEXT_STYLE_LIST = ['outline' /* the default */, 'plain'];
export const TEXT_LINE = 1.25;

// The language of a text typed, which names the fonts it is set in: kana is Japanese, hangul Korean;
// Chinese characters alone are of the language the editor is in (Japanese in a Japanese editor, else
// Chinese). Kept with the text when it is made, so it is drawn alike whatever the editor's language later.
export function textLangOf(text, languageShown = '') {
  const said = String(text ?? '');
  if (/[\u3040-\u30ff\u31f0-\u31ff]/.test(said)) return 'ja';
  if (/[\uac00-\ud7af\u1100-\u11ff]/.test(said)) return 'ko';
  if (/[\u3400-\u9fff\uf900-\ufaff]/.test(said)) return cjkLanguageOf(languageShown) === 'ja' ? 'ja' : cjkLanguageOf(languageShown) || 'zh';
  return languageShown || 'en';
}

// the fonts of a text of a language: Latin letters in Segoe UI, Chinese and Japanese characters in the
// fonts of the text's own language, never patched from another (@react-comp-misc/mui/README.md#the-language-shown)
export function textFontOf(lang) {
  return `'Segoe UI', ${CJK_FONT_BY_LANGUAGE[cjkLanguageOf(lang)] ?? CJK_FONT_BY_LANGUAGE.ja}, sans-serif`;
}

const escape = (text) => String(text).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const number = (value) => String(Math.round(value * 100) / 100);

// a rectangle said from any two corners: its top left and its positive size
export function rectNormal({ x, y, w, h }) {
  return { x: w < 0 ? x + w : x, y: h < 0 ? y + h : y, w: Math.abs(w), h: Math.abs(h) };
}

// a text measured: by the page's measure when it gave one, else estimated (wide characters as one size,
// the others a little over half)
let textMeasure = null;
export function textMeasureSet(measure) { textMeasure = measure; }
const textWeightOf = (shape) => (shape.textStyle === 'plain' ? 600 : 700);
function textLineWidth(line, shape) {
  if (textMeasure) return textMeasure(line, shape.size, textFontOf(shape.lang ?? textLangOf(shape.text)), textWeightOf(shape));
  let width = 0;
  for (const character of line) width += character.codePointAt(0) > 0x2e7f ? shape.size : shape.size * 0.56;
  return width;
}

// a character of a writing without spaces between words (Chinese, Japanese, Korean): a line may break
// before any of them
const isWideCharacter = (character) => character.codePointAt(0) > 0x2e7f;

// a line broken where it would be wider than `width`: between words, before a wide character; a word
// wider than the line alone stands on a line of its own, whole (as a page sets it), never cut
function lineWrap(line, width, shape) {
  const pieceList = line.match(/[\u2e80-\uffff]|[^\s\u2e80-\uffff]+\s*|\s+/gu) ?? [''];
  const out = [];
  let now = '';
  const push = () => { out.push(now.replace(/\s+$/, '')); now = ''; };
  for (const piece of pieceList) {
    if (textLineWidth(now + piece.replace(/\s+$/, ''), shape) <= width || now === '') {
      now += piece;
    } else {
      push();
      now = piece.replace(/^\s+/, '');
    }
  }
  out.push(now.replace(/\s+$/, ''));
  return out;
}

// the lines of a text as they are drawn: its own lines, each broken at its width when it has one
export function textLineListOf(shape) {
  const lineList = String(shape.text ?? '').split('\n');
  if (!(shape.w > 0)) return lineList;
  return lineList.flatMap((line) => lineWrap(line, shape.w, shape));
}

// the rectangle holding a shape: { x, y, w, h }
export function shapeBounds(shape) {
  if (shape.kind === 'line' || shape.kind === 'arrow') {
    return rectNormal({ x: shape.x1, y: shape.y1, w: shape.x2 - shape.x1, h: shape.y2 - shape.y1 });
  }
  if (shape.kind === 'pen') {
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of shape.pointList) {
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
    }
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }
  if (shape.kind === 'text') {
    const lineList = textLineListOf(shape);
    // a box of its own width, wider where a word is wider than it
    const widest = Math.max(...lineList.map((line) => textLineWidth(line, shape)), shape.size);
    const w = shape.w > 0 ? Math.max(shape.w, widest) : widest;
    return { x: shape.x, y: shape.y, w, h: lineList.length * shape.size * TEXT_LINE };
  }
  return rectNormal(shape);
}

// whether a shape holds enough to be kept (a press without a drag draws nothing)
export function shapeIsWorth(shape) {
  if (shape.kind === 'text') return String(shape.text ?? '').trim() !== '';
  if (shape.kind === 'pen') return shape.pointList.length > 1;
  const { w, h } = shapeBounds(shape);
  return shape.kind === 'line' || shape.kind === 'arrow' ? Math.hypot(w, h) >= 3 : w >= 3 && h >= 3;
}

export function shapeMove(shape, dx, dy) {
  if (shape.kind === 'line' || shape.kind === 'arrow') return { ...shape, x1: shape.x1 + dx, y1: shape.y1 + dy, x2: shape.x2 + dx, y2: shape.y2 + dy };
  if (shape.kind === 'pen') return { ...shape, pointList: shape.pointList.map(([x, y]) => [x + dx, y + dy]) };
  return { ...shape, x: shape.x + dx, y: shape.y + dy };
}

// a shape of an image made larger or smaller with it
export function shapeScale(shape, sx, sy) {
  const s = (sx + sy) / 2;
  const width = shape.width === undefined ? undefined : Math.max(1, shape.width * s);
  if (shape.kind === 'line' || shape.kind === 'arrow') return { ...shape, x1: shape.x1 * sx, y1: shape.y1 * sy, x2: shape.x2 * sx, y2: shape.y2 * sy, width };
  if (shape.kind === 'pen') return { ...shape, pointList: shape.pointList.map(([x, y]) => [x * sx, y * sy]), width };
  if (shape.kind === 'text') return { ...shape, x: shape.x * sx, y: shape.y * sy, size: Math.max(6, shape.size * s), ...(shape.w > 0 ? { w: shape.w * sx } : {}) };
  return { ...shape, x: shape.x * sx, y: shape.y * sy, w: shape.w * sx, h: shape.h * sy, width };
}

// The ways a text follows its box made larger or smaller (edit.textResize): its lines broken at the new
// width, its letters as they were (wrap); its letters as much larger as its box (scale)
export const TEXT_RESIZE_LIST = ['wrap' /* the default */, 'scale'];

// A shape fitted from one box to another, as its handles are dragged (a box: { x, y, w, h }, of the
// shape or of several shapes together): its points moved with the box, its lines as thick as they were.
// A text: textResize wrap, its lines broken at its width made as much wider (its letters as they were);
// scale, its letters `scale` times as large (by the handle dragged: a corner both ways, a side its own)
export function shapeFit(shape, from, to, { textResize = 'wrap', scale } = {}) {
  const sx = from.w > 0 ? to.w / from.w : 1;
  const sy = from.h > 0 ? to.h / from.h : 1;
  const mapX = (x) => to.x + (x - from.x) * sx;
  const mapY = (y) => to.y + (y - from.y) * sy;
  const round = (value) => Math.round(value * 10) / 10;
  if (shape.kind === 'line' || shape.kind === 'arrow') return { ...shape, x1: round(mapX(shape.x1)), y1: round(mapY(shape.y1)), x2: round(mapX(shape.x2)), y2: round(mapY(shape.y2)) };
  if (shape.kind === 'pen') return { ...shape, pointList: shape.pointList.map(([x, y]) => [round(mapX(x)), round(mapY(y))]) };
  if (shape.kind === 'text') {
    const box = shapeBounds(shape);
    if (textResize === 'scale') {
      const s = scale ?? Math.sqrt(sx * sy);
      return { ...shape, x: round(mapX(shape.x)), y: round(mapY(shape.y)), size: Math.max(4, round(shape.size * s)), ...(shape.w > 0 ? { w: round(shape.w * s) } : {}) };
    }
    // the width is the box's: its left and right edges where they are taken; the size stays
    const left = mapX(box.x);
    return { ...shape, x: round(left), y: round(mapY(shape.y)), w: Math.max(shape.size, round(mapX(box.x + box.w) - left)) };
  }
  const box = rectNormal(shape);
  const left = mapX(box.x);
  const top = mapY(box.y);
  return { ...shape, x: round(left), y: round(top), w: round(mapX(box.x + box.w) - left), h: round(mapY(box.y + box.h) - top) };
}

// the box holding several shapes together
export function shapeListBounds(shapeList) {
  const boxList = shapeList.map(shapeBounds);
  if (!boxList.length) return null;
  const x0 = Math.min(...boxList.map((box) => box.x));
  const y0 = Math.min(...boxList.map((box) => box.y));
  const x1 = Math.max(...boxList.map((box) => box.x + box.w));
  const y1 = Math.max(...boxList.map((box) => box.y + box.h));
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

// A line through points as the data of an SVG path. isSmooth: a curve through the middles of its
// stretches, each point the control of the curve around it, so a line drawn by hand shows no corner
// where the pointer was read; its first and last points stay its ends.
export function pathOf(pointList, isSmooth = false) {
  const at = (point) => `${number(point[0])},${number(point[1])}`;
  if (!isSmooth || pointList.length < 3) return `M${pointList.map(at).join('L')}`;
  let data = `M${at(pointList[0])}`;
  for (let index = 1; index < pointList.length - 1; index += 1) {
    const [point, next] = [pointList[index], pointList[index + 1]];
    data += `Q${at(point)} ${at([(point[0] + next[0]) / 2, (point[1] + next[1]) / 2])}`;
  }
  return `${data}L${at(pointList[pointList.length - 1])}`;
}

// the head of an arrow at (x2, y2): three points of a triangle, as long as its line is thick; base:
// where the line of the arrow ends, inside the head
export function arrowHead(shape) {
  const angle = Math.atan2(shape.y2 - shape.y1, shape.x2 - shape.x1);
  const length = Math.max(14, shape.width * 5);
  const spread = Math.PI / 7;
  const point = (turn, distance) => [shape.x2 - Math.cos(angle + turn) * distance, shape.y2 - Math.sin(angle + turn) * distance];
  return { tip: [shape.x2, shape.y2], left: point(spread, length), right: point(-spread, length), base: point(0, length * 0.8) };
}

// the width of the white edge of an outlined text of a size (half of it shows, outside the letters)
export const textEdgeOf = (size) => Math.max(3, size * 0.2);
// the id of the shadow of a text: one in a page, as its shape is
const textShadowIdOf = (shape) => `scap-shadow-${String(shape.id).replace(/[^A-Za-z0-9_-]/g, '_')}`;

// the SVG of what a shape draws, as a text. isHitShown: a wide invisible line over thin shapes, so the
// pointer finds them (the page); left out of the picture that is saved
export function shapeBody(shape, { isHitShown = false } = {}) {
  const stroke = `stroke="${escape(shape.color)}" stroke-width="${number(shape.width ?? 1)}" stroke-linecap="round" stroke-linejoin="round" fill="none"`;
  const hit = (body) => (isHitShown ? body.replace(/stroke="[^"]*" stroke-width="[^"]*"/, `stroke="transparent" stroke-width="${number(Math.max(12, (shape.width ?? 1) + 8))}"`).replace(/fill="[^"]*"/, 'fill="none"') : '');
  let body = '';
  if (shape.kind === 'rect') {
    const { x, y, w, h } = rectNormal(shape);
    body = `<rect x="${number(x)}" y="${number(y)}" width="${number(w)}" height="${number(h)}" ${stroke}/>`;
    body = hit(body) + body;
  } else if (shape.kind === 'ellipse') {
    const { x, y, w, h } = rectNormal(shape);
    body = `<ellipse cx="${number(x + w / 2)}" cy="${number(y + h / 2)}" rx="${number(w / 2)}" ry="${number(h / 2)}" ${stroke}/>`;
    body = hit(body) + body;
  } else if (shape.kind === 'highlight') {
    const { x, y, w, h } = rectNormal(shape);
    body = `<rect x="${number(x)}" y="${number(y)}" width="${number(w)}" height="${number(h)}" fill="${escape(shape.color)}" fill-opacity="0.35" style="mix-blend-mode:multiply"/>`;
  } else if (shape.kind === 'line') {
    body = `<line x1="${number(shape.x1)}" y1="${number(shape.y1)}" x2="${number(shape.x2)}" y2="${number(shape.y2)}" ${stroke}/>`;
    body = hit(body) + body;
  } else if (shape.kind === 'arrow') {
    const head = arrowHead(shape);
    const line = `<line x1="${number(shape.x1)}" y1="${number(shape.y1)}" x2="${number(head.base[0])}" y2="${number(head.base[1])}" ${stroke}/>`;
    body = `${hit(line)}${line}<polygon points="${[head.tip, head.left, head.right].map((point) => point.map(number).join(',')).join(' ')}" fill="${escape(shape.color)}" stroke="${escape(shape.color)}" stroke-width="1" stroke-linejoin="round"/>`;
  } else if (shape.kind === 'pen') {
    const path = shape.isSmooth
      ? `<path d="${pathOf(shape.pointList, true)}" ${stroke}/>`
      : `<polyline points="${shape.pointList.map((point) => point.map(number).join(',')).join(' ')}" ${stroke}/>`;
    body = hit(path) + path;
  } else if (shape.kind === 'text') {
    const lineList = textLineListOf(shape);
    const spans = lineList.map((line, index) => `<tspan x="${number(shape.x)}" y="${number(shape.y + shape.size * (index * TEXT_LINE + 0.95))}">${escape(line) || ' '}</tspan>`).join('');
    const font = `font-family="${escape(textFontOf(shape.lang ?? textLangOf(shape.text)))}" font-size="${number(shape.size)}"`;
    // the pointer finds a text anywhere in the rectangle holding it, between the letters too
    const box = shapeBounds(shape);
    const hitBox = isHitShown ? `<rect x="${number(box.x)}" y="${number(box.y)}" width="${number(box.w)}" height="${number(box.h)}" fill="transparent"/>` : '';
    if (shape.textStyle === 'plain') {
      body = `${hitBox}<text ${font} font-weight="600" fill="${escape(shape.color)}" xml:space="preserve">${spans}</text>`;
    } else {
      // a wide edge of white around the letters and a soft shadow under them: read over any picture
      const id = textShadowIdOf(shape);
      const shadow = `<filter id="${id}" x="-20%" y="-20%" width="140%" height="160%" color-interpolation-filters="sRGB"><feDropShadow dx="${number(shape.size * 0.04)}" dy="${number(shape.size * 0.08)}" stdDeviation="${number(shape.size * 0.07)}" flood-color="#000000" flood-opacity="0.45"/></filter>`;
      body = `${hitBox}<defs>${shadow}</defs><text ${font} font-weight="700" fill="${escape(shape.color)}" stroke="#ffffff" stroke-width="${number(textEdgeOf(shape.size))}" stroke-linejoin="round" paint-order="stroke" filter="url(#${id})" xml:space="preserve">${spans}</text>`;
    }
  }
  return body;
}

// the SVG of a shape: what it draws, under its id
export function shapeSvg(shape, option) {
  return `<g data-shape-id="${escape(shape.id)}">${shapeBody(shape, option)}</g>`;
}

// the whole SVG of what is drawn over an image of a width and a height: a picture of its own
export function shapeListSvg(shapeList, width, height, offset = { x: 0, y: 0 }) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="${offset.x} ${offset.y} ${width} ${height}">${shapeList.map((shape) => shapeSvg(shape)).join('')}</svg>`;
}
