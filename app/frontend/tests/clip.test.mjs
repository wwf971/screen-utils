// Shapes on the clipboard (src/draw/clip.js): written as a text, read back checked shape by shape,
// pasted where they were, a step aside over the very shapes they came from, inside the image.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clipPlace, clipRead, clipText } from '../src/draw/clip.js';

const rect = { id: 'r', kind: 'rect', x: 10, y: 20, w: 30, h: 40, color: '#e7000b', width: 3 };
const text = { id: 't', kind: 'text', x: 50, y: 60, text: '見て', color: '#0a0a0a', size: 20, textStyle: 'plain', lang: 'ja' };
const idMake = () => { let count = 0; return () => `p${(count += 1)}`; };

test('shapes copied are read back as they were', () => {
  const said = clipText([rect, text], { width: 800, height: 600 });
  assert.deepEqual(clipRead(said), { shapeList: [rect, text] });
});

test('what is not shapes copied by the app is no paste of shapes', () => {
  assert.equal(clipRead(''), null);
  assert.equal(clipRead('hello'), null);
  assert.equal(clipRead('{"format":"screen-capture.shapes"'), null);
  assert.equal(clipRead(JSON.stringify({ format: 'another', shapeList: [rect] })), null);
  // a clipboard is written by anyone: a shape is taken only as the app draws it
  const read = clipRead(JSON.stringify({ format: 'screen-capture.shapes', shapeList: [rect, { kind: 'script', color: 'x' }, { ...rect, x: 'NaN' }, { ...text, textStyle: 'blink', onload: 'x' }] }));
  assert.equal(read.shapeList.length, 2);
  assert.equal(read.shapeList[1].textStyle, undefined);
  assert.equal(read.shapeList[1].onload, undefined);
  assert.equal(clipRead(JSON.stringify({ format: 'screen-capture.shapes', shapeList: [{ kind: 'pen', pointList: [[1, 1]], color: '#000', width: 2 }] })), null);
});

test('a paste lands where the shapes were, with new ids', () => {
  assert.deepEqual(clipPlace([], [rect], 800, 600, idMake()), [{ ...rect, id: 'p1' }]);
});

test('a paste over the very shapes it came from steps down and right, again at each paste', () => {
  const once = clipPlace([rect, text], [rect, text], 800, 600, idMake());
  assert.deepEqual(once.map((shape) => [shape.x, shape.y]), [[26, 36], [66, 76]]);
  const twice = clipPlace([rect, text, ...once], [rect, text], 800, 600, idMake());
  assert.deepEqual(twice.map((shape) => [shape.x, shape.y]), [[42, 52], [82, 92]]);
  // the shapes of the image keep their keys in another order than those read from the clipboard
  const drawn = { id: 'd', kind: 'rect', color: '#e7000b', width: 3, x: 10, y: 20, w: 30, h: 40 };
  assert.equal(clipPlace([drawn], clipRead(clipText([drawn], { width: 800, height: 600 })).shapeList, 800, 600, idMake())[0].x, 26);
  // over another shape only: where they were
  assert.deepEqual(clipPlace([{ ...rect, color: '#000' }], [rect], 800, 600, idMake())[0].x, 10);
});

test('shapes standing out of a smaller image are moved inside it as a whole', () => {
  const far = { ...rect, x: 700, y: 550 };
  const placed = clipPlace([], [far, { ...far, id: 'b', x: 650 }], 400, 300, idMake());
  assert.deepEqual(placed.map((shape) => [shape.x, shape.y]), [[370, 260], [320, 260]]);
  // larger than the image: from its top left
  assert.deepEqual(clipPlace([], [{ ...rect, x: -50, w: 900 }], 400, 300, idMake())[0].x, 0);
});

test('a line drawn by hand stays one when copied', () => {
  const pen = { id: 'p', kind: 'pen', pointList: [[0, 0], [3.5, 1.2], [7, 0]], color: '#000', width: 2, isSmooth: true };
  assert.deepEqual(clipRead(clipText([pen], { width: 100, height: 100 })).shapeList, [pen]);
});
