// Fills, mosaics and the lasso (src/draw/shape.js, src/draw/mosaic.js): an area shows its fill, an open
// lasso keeps its own without showing it; a mosaic is a pattern of the image in blocks, the same on the
// page and in the picture saved; the eraser leaves a filled area whole; shapes copied keep their paints.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clipRead, clipText } from '../src/draw/clip.js';
import { eraseStep } from '../src/draw/erase.js';
import { mosaicPixels } from '../src/draw/mosaic.js';
import { mosaicDefs, mosaicIdOf, mosaicSizeListOf, pathOf, shapeBounds, shapeFillShown, shapeIsWorth, shapeListSvg, shapeMove, shapeScale, shapeSvg } from '../src/draw/shape.js';

const rect = { id: 'r', kind: 'rect', x: 10, y: 10, w: 40, h: 30, color: '#e7000b', width: 2 };
const square = [[0, 0], [40, 0], [40, 40], [0, 40]];
const lasso = { id: 'l', kind: 'lasso', pointList: square, isClosed: true, color: '#2b7fff', width: 2, fill: '#00a63e' };
const erase = (shapeList, place, mode = 'part') => { let count = 0; return eraseStep(shapeList, place, place, { size: 6, mode, idNew: () => `n${(count += 1)}` }); };

test('an area shows its fill; an open lasso keeps its fill without showing it', () => {
  assert.equal(shapeFillShown(rect), false);
  assert.equal(shapeFillShown({ ...rect, fill: 'none' }), false);
  assert.equal(shapeFillShown({ ...rect, fill: '#0a0a0a' }), true);
  assert.equal(shapeFillShown(lasso), true);
  assert.equal(shapeFillShown({ ...lasso, isClosed: false }), false);
  assert.equal(shapeFillShown({ id: 'p', kind: 'pen', pointList: square, color: '#000', width: 1, fill: '#000' }), false);
  assert.match(shapeSvg({ ...rect, fill: '#0a0a0a' }), /<rect [^>]*stroke="#e7000b"[^>]*fill="#0a0a0a"/);
  assert.match(shapeSvg({ ...lasso, isClosed: false }), /<path [^>]*fill="none"/);
  assert.match(shapeSvg(lasso), /<path d="M[^"]*Z" [^>]*fill="#00a63e"/);
});

test('no line is for a filled area alone: a shape showing nothing is not kept', () => {
  assert.equal(shapeIsWorth({ ...rect, color: 'none' }), false);
  assert.equal(shapeIsWorth({ ...rect, color: 'none', fill: 'mosaic' }), true);
  assert.match(shapeSvg({ ...rect, color: 'none', fill: '#0a0a0a' }), /stroke="none"/);
  assert.equal(shapeIsWorth({ ...lasso, color: 'none', isClosed: false }), false);
  assert.equal(shapeIsWorth({ ...lasso, pointList: square.slice(0, 2) }), false);
  assert.equal(shapeIsWorth({ ...lasso, pointList: square.slice(0, 2), isClosed: false }), true);
});

test('a closed line drawn by hand goes round with no corner where it was closed', () => {
  assert.equal(pathOf(square, false, true), 'M0,0L40,0L40,40L0,40Z');
  // from the middle of its last stretch, through every point, back to it
  assert.equal(pathOf(square, true, true), 'M0,20Q0,0 20,0Q40,0 40,20Q40,40 20,40Q0,40 0,20Z');
  assert.deepEqual(shapeBounds(lasso), { x: 0, y: 0, w: 40, h: 40 });
  assert.deepEqual(shapeMove(lasso, 5, 6).pointList[2], [45, 46]);
});

test('a mosaic is a pattern of the image in blocks, named by its size, grey until it is made', () => {
  const mosaicRect = { ...rect, color: 'none', fill: 'mosaic', mosaicSize: 8 };
  const mosaicPen = { id: 'p', kind: 'pen', pointList: square, color: 'mosaic', width: 20 };
  assert.match(shapeSvg(mosaicRect), new RegExp(`fill="url\\(#${mosaicIdOf(8)}\\) #9e9e9e"`));
  assert.match(shapeSvg(mosaicPen), new RegExp(`stroke="url\\(#${mosaicIdOf(12)}\\) #9e9e9e"`));
  // a mosaic not shown (the fill of an open lasso) asks for no pattern
  assert.deepEqual(mosaicSizeListOf([mosaicRect, mosaicPen, { ...lasso, fill: 'mosaic', mosaicSize: 30, isClosed: false }, rect]), [8, 12]);
  const defs = mosaicDefs({ 8: { url: 'data:image/png;base64,AA', width: 7, height: 5 } });
  assert.match(defs, /<pattern id="scap-mosaic-8" patternUnits="userSpaceOnUse" x="0" y="0" width="56" height="40">/);
  assert.match(defs, /style="image-rendering:pixelated"/);
  // the picture saved holds the patterns its shapes name
  const svg = shapeListSvg([mosaicRect], 50, 40, { x: 0, y: 0 }, { 8: { url: 'data:image/png;base64,AA', width: 7, height: 5 } });
  assert.ok(svg.indexOf('<pattern id="scap-mosaic-8"') < svg.indexOf('url(#scap-mosaic-8)'));
  // scaled with its image, it stays as coarse over the picture
  assert.equal(shapeScale(mosaicRect, 0.5, 0.5).mosaicSize, 4);
  assert.equal(shapeScale(mosaicRect, 0.1, 0.1).mosaicSize, 2);
});

test('the blocks of a mosaic are the averages of what they hold, the last ones of what is left', () => {
  // 3 x 2 pixels, blocks of 2: two blocks across, one down
  const rgba = Uint8ClampedArray.from([
    0, 0, 0, 255, 100, 0, 0, 255, 50, 50, 50, 255,
    0, 100, 0, 255, 0, 0, 100, 255, 150, 150, 150, 255,
  ]);
  const blocks = mosaicPixels(rgba, 3, 2, 2);
  assert.deepEqual([blocks.width, blocks.height], [2, 1]);
  assert.deepEqual([...blocks.rgba], [25, 25, 25, 255, 100, 100, 100, 255]);
});

test('the eraser leaves a filled area whole, and removes it whole by a press anywhere inside', () => {
  const filled = { ...rect, fill: '#0a0a0a' };
  const passed = erase([filled], { x: 10, y: 25 });
  assert.equal(passed.isWholePassed, true);
  assert.equal(passed.shapeList[0], filled);
  assert.deepEqual(erase([filled], { x: 30, y: 25 }, 'shape').shapeList, []);
  // an outline alone is not touched inside it
  assert.equal(erase([rect], { x: 30, y: 25 }, 'shape').shapeList.length, 1);
});

test('a lasso is cut as a line: open, into pens; closed with no fill, its outline into pens', () => {
  const open = { ...lasso, fill: undefined, isClosed: false };
  const cutOpen = erase([open], { x: 40, y: 20 }).shapeList;
  assert.deepEqual(cutOpen.map((shape) => shape.kind), ['pen', 'pen']);
  assert.equal(cutOpen[0].id, 'l');
  const ring = { ...lasso, fill: 'none' };
  // cut once, a closed line is one piece going over where it was closed
  const cutRing = erase([ring], { x: 40, y: 20 }).shapeList;
  assert.deepEqual(cutRing.map((shape) => shape.kind), ['pen']);
  // it begins where the eraser (3) and half the line (1) end, below the press
  assert.deepEqual(cutRing[0].pointList[0], [40, 24]);
});

test('shapes copied keep their fills, their mosaics and a lasso closed', () => {
  const list = [{ ...rect, fill: 'mosaic', mosaicSize: 9 }, lasso, { ...lasso, id: 'o', isClosed: false }];
  const back = clipRead(clipText(list, { width: 100, height: 100 })).shapeList;
  assert.deepEqual(back, list);
  // a fill of no area is not read; a lasso of two points is no closed one
  const [arrow] = clipRead(clipText([{ id: 'a', kind: 'arrow', x1: 0, y1: 0, x2: 9, y2: 9, color: '#000', width: 2, fill: '#fff' }], { width: 9, height: 9 })).shapeList;
  assert.equal(arrow.fill, undefined);
  const [short] = clipRead(clipText([{ ...lasso, pointList: square.slice(0, 2) }], { width: 9, height: 9 })).shapeList;
  assert.equal(short.isClosed, false);
});
