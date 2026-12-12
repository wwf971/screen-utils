// The eraser (src/draw/erase.js): what is left of the shapes after it passed, in its two modes; a line
// cut where it passes, each kind of shape into what is left of it; what is not touched left as it is.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { eraseStep } from '../src/draw/erase.js';
import { shapeSvg } from '../src/draw/shape.js';

const idMake = () => { let count = 0; return () => `n${(count += 1)}`; };
const at = (x, y) => ({ x, y });
// the eraser, 10 wide, pressed at a place or dragged from one to another
const erase = (shapeList, from, to = from, mode = 'part', size = 10) => eraseStep(shapeList, from, to, { size, mode, idNew: idMake() });

const line = { id: 'l', kind: 'line', x1: 0, y1: 50, x2: 100, y2: 50, color: '#e7000b', width: 4 };
const pen = { id: 'p', kind: 'pen', pointList: [[0, 0], [50, 0], [50, 50], [100, 50]], color: '#2b7fff', width: 2 };
const rect = { id: 'r', kind: 'rect', x: 100, y: 100, w: 100, h: 60, color: '#e7000b', width: 2 };
const ellipse = { id: 'e', kind: 'ellipse', x: 0, y: 0, w: 200, h: 100, color: '#e7000b', width: 2 };
const arrow = { id: 'a', kind: 'arrow', x1: 0, y1: 0, x2: 200, y2: 0, color: '#2b7fff', width: 4 };
const text = { id: 't', kind: 'text', x: 10, y: 10, text: 'abc', color: '#0a0a0a', size: 20 };
const highlight = { id: 'h', kind: 'highlight', x: 10, y: 100, w: 80, h: 20, color: '#f5c400', width: 3 };

test('what the eraser does not touch is left as it is: the same list, the same shapes', () => {
  const list = [line, pen, rect];
  assert.equal(erase(list, at(300, 300)).shapeList, list);
  // within the rectangle holding the line, but farther from it than the eraser and the line are wide
  assert.equal(erase(list, at(50, 58)).shapeList, list);
  // inside a rectangle, which is its outline alone
  assert.equal(erase(list, at(150, 130)).shapeList, list);
  const cut = erase(list, at(50, 50)).shapeList;
  assert.notEqual(cut, list);
  assert.equal(cut[cut.length - 1], rect);
});

test('a line is cut across where the eraser touches it: two lines, the first the line it was', () => {
  const { shapeList } = erase([line], at(50, 50));
  // the middle line is cut 5 + 2 from the eraser's middle: the round ends touch the eraser's edge
  assert.deepEqual(shapeList, [{ ...line, x2: 43 }, { ...line, id: 'n1', x1: 57 }]);
  // a touch at its edge alone cuts it too
  assert.equal(erase([line], at(50, 56)).shapeList.length, 2);
  // at its end: one line, shorter
  assert.deepEqual(erase([line], at(100, 50)).shapeList, [{ ...line, x2: 93 }]);
});

test('a drag erases everything between two moves of the pointer', () => {
  // along the line, from a place to another: what is between is gone, without a place in between
  assert.deepEqual(erase([line], at(30, 50), at(70, 50)).shapeList, [{ ...line, x2: 23 }, { ...line, id: 'n1', x1: 77 }]);
  // across three upright lines at once
  const uprights = [20, 50, 80].map((x) => ({ id: `u${x}`, kind: 'line', x1: x, y1: 0, x2: x, y2: 100, color: '#000', width: 2 }));
  const { shapeList } = erase(uprights, at(0, 50), at(100, 50));
  assert.equal(shapeList.length, 6);
  assert.deepEqual(shapeList.map((one) => [one.y1, one.y2]), [[0, 44], [56, 100], [0, 44], [56, 100], [0, 44], [56, 100]]);
  // along the whole of it: nothing is left
  assert.deepEqual(erase([line], at(0, 50), at(100, 50)).shapeList, []);
});

test('a pen is cut into pens, its corners kept; a rest shorter than its line is thick is dropped', () => {
  const { shapeList } = erase([pen], at(50, 25));
  assert.deepEqual(shapeList, [
    { ...pen, pointList: [[0, 0], [50, 0], [50, 19]] },
    { ...pen, id: 'n1', pointList: [[50, 31], [50, 50], [100, 50]] },
  ]);
  // at its first corner: the rest of the first stretch and of the second
  const corner = erase([pen], at(50, 0)).shapeList;
  assert.deepEqual(corner.map((one) => one.pointList), [[[0, 0], [44, 0]], [[50, 6], [50, 50], [100, 50]]]);
  // a rest of one pixel, of a pen two wide, is not kept; a rest of three is
  const short = { ...pen, pointList: [[0, 0], [7, 0]] };
  assert.deepEqual(erase([short], at(7, 0)).shapeList, []);
  assert.deepEqual(erase([short], at(9, 0)).shapeList, [{ ...short, pointList: [[0, 0], [3, 0]] }]);
});

test('a rectangle and an ellipse are cut into pens: their outline, no longer closed', () => {
  // the top edge of the rectangle cut: one piece going round the three other edges, through the corner it began at
  const { shapeList } = erase([rect], at(150, 100));
  assert.equal(shapeList.length, 1);
  assert.deepEqual(shapeList[0], { id: 'r', kind: 'pen', pointList: [[156, 100], [200, 100], [200, 160], [100, 160], [100, 100], [144, 100]], color: '#e7000b', width: 2 });
  // two edges cut: two pieces
  assert.deepEqual(erase([rect], at(90, 130), at(210, 130)).shapeList.map((one) => one.kind), ['pen', 'pen']);
  // an ellipse: one open pen whose ends stand on it, 6 from where the eraser was pressed
  const round = erase([ellipse], at(100, 0)).shapeList;
  assert.equal(round.length, 1);
  const { pointList } = round[0];
  for (const [x, y] of [pointList[0], pointList[pointList.length - 1]]) {
    assert.ok(Math.abs(Math.hypot(x - 100, y) - 6) < 0.02, `an end 6 from the eraser: ${x}, ${y}`);
    assert.ok(Math.abs(((x - 100) / 100) ** 2 + ((y - 50) / 50) ** 2 - 1) < 0.01, `an end on the ellipse: ${x}, ${y}`);
  }
  assert.ok(pointList.length > 40);
});

test('an arrow keeps its head while the eraser does not touch it', () => {
  // its line cut: a line, and the arrow from the cut to its tip
  const cut = erase([arrow], at(100, 0)).shapeList;
  assert.deepEqual(cut, [{ id: 'a', kind: 'line', x1: 0, y1: 0, x2: 93, y2: 0, color: '#2b7fff', width: 4 }, { ...arrow, id: 'n1', x1: 107 }]);
  // its head touched: the head is gone, a line is left up to where the head began
  const headless = erase([arrow], at(195, 0)).shapeList;
  assert.deepEqual(headless, [{ id: 'a', kind: 'line', x1: 0, y1: 0, x2: 184, y2: 0, color: '#2b7fff', width: 4 }]);
  // a wing of the head, off its line, counts as the head
  assert.equal(erase([arrow], at(184, 10)).shapeList[0].kind, 'line');
  // its line erased up to its head: the head is left, still an arrow pointing the same way
  const alone = erase([arrow], at(0, 0), at(170, 0)).shapeList;
  assert.equal(alone.length, 1);
  assert.deepEqual([alone[0].kind, alone[0].x1, alone[0].y1, alone[0].x2, alone[0].y2], ['arrow', 177, 0, 200, 0]);
  assert.ok(shapeSvg(alone[0]).includes('<polygon points="200,0 '));
  // an arrow no longer than its head is its head: touched, nothing is left
  assert.deepEqual(erase([{ ...arrow, x1: 190 }], at(195, 0)).shapeList, []);
});

test('a text and a highlighted area are not cut: the eraser of parts passes over them, and says so', () => {
  const list = [text, highlight, line];
  const passed = erase(list, at(20, 20));
  assert.equal(passed.shapeList, list);
  assert.equal(passed.isWholePassed, true);
  assert.equal(erase(list, at(50, 110)).isWholePassed, true);
  assert.equal(erase(list, at(300, 300)).isWholePassed, false);
  assert.equal(erase(list, at(50, 50)).isWholePassed, false);
});

test('the eraser of whole shapes removes every shape it touches, and nothing else', () => {
  const down = { id: 'a', kind: 'arrow', x1: 300, y1: 0, x2: 300, y2: 200, color: '#2b7fff', width: 4 };
  const round = { id: 'e', kind: 'ellipse', x: 300, y: 300, w: 100, h: 50, color: '#e7000b', width: 2 };
  const list = [line, rect, round, down, text, highlight];
  const left = (from, to) => erase(list, from, to, 'shape').shapeList.map((shape) => shape.id).join('');
  assert.equal(erase(list, at(500, 500), at(500, 500), 'shape').shapeList, list);
  assert.equal(left(at(75, 50)), 'reath');             // the line
  assert.equal(left(at(20, 20)), 'lreah');             // the text
  assert.equal(left(at(50, 110)), 'lreat');            // inside the highlighted area
  assert.equal(left(at(150, 130)), 'lreath');          // inside the rectangle, which is its outline alone
  assert.equal(left(at(150, 100)), 'leath');           // on its outline
  assert.equal(left(at(350, 300)), 'lrath');           // the top of the ellipse
  assert.equal(left(at(350, 325)), 'lreath');          // inside the ellipse
  assert.equal(left(at(312, 182)), 'lreth');           // a wing of the arrow's head
  assert.equal(left(at(0, 105), at(400, 105)), 'let'); // a drag across the highlighted area, the rectangle and the arrow
});

test('many moves over a long pen answer at once', () => {
  const pointList = [];
  for (let index = 0; index < 20000; index += 1) pointList.push([index / 10, 500 + Math.sin(index / 50) * 200]);
  let list = [{ id: 'long', kind: 'pen', pointList, color: '#000', width: 3 }];
  const idNew = idMake();
  const started = performance.now();
  // a drag across it, a move a pixel: 2000 moves
  for (let x = 0; x < 2000; x += 1) list = eraseStep(list, at(x, 400 + (x % 200)), at(x + 1, 400 + ((x + 1) % 200)), { size: 12, mode: 'part', idNew }).shapeList;
  const took = performance.now() - started;
  assert.ok(list.length > 1, 'the pen is cut');
  assert.ok(took < 1500, `2000 moves took ${Math.round(took)}ms`);
});

test('what is left of a line drawn by hand is drawn by hand too; of a rectangle, straight', () => {
  const smooth = erase([{ ...pen, isSmooth: true }], at(50, 25)).shapeList;
  assert.deepEqual(smooth.map((one) => one.isSmooth), [true, true]);
  assert.equal(erase([rect], at(150, 100)).shapeList[0].isSmooth, undefined);
});
