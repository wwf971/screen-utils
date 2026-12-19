// What is drawn over an image (src/draw/shape.js): where a shape is, a shape moved and scaled, the SVG
// that draws it for the page and for the picture that is saved.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pathOf, rectNormal, shapeBounds, shapeFit, shapeIsWorth, shapeListBounds, shapeListSvg, shapeMove, shapeScale, shapeSvg, textFontOf, textLangOf, textLineListOf } from '../src/draw/shape.js';

const rect = { id: 'a', kind: 'rect', x: 10, y: 20, w: 30, h: 40, color: '#e7000b', width: 3 };
const arrow = { id: 'b', kind: 'arrow', x1: 0, y1: 0, x2: 100, y2: 0, color: '#2b7fff', width: 4 };
const text = { id: 'c', kind: 'text', x: 5, y: 6, text: 'a <b> & "c"\n見て', color: '#0a0a0a', size: 20 };

test('a rectangle said from any two corners is its top left and its size', () => {
  assert.deepEqual(rectNormal({ x: 50, y: 60, w: -30, h: -40 }), { x: 20, y: 20, w: 30, h: 40 });
  assert.deepEqual(shapeBounds(arrow), { x: 0, y: 0, w: 100, h: 0 });
  assert.equal(shapeBounds(text).h, 2 * 20 * 1.25);
});

test('a press without a drag draws nothing', () => {
  assert.equal(shapeIsWorth({ ...rect, w: 1, h: 1 }), false);
  assert.equal(shapeIsWorth(rect), true);
  assert.equal(shapeIsWorth({ ...arrow, x2: 1 }), false);
  assert.equal(shapeIsWorth({ ...text, text: '  ' }), false);
  assert.equal(shapeIsWorth({ id: 'p', kind: 'pen', pointList: [[1, 1]], color: '#000', width: 2 }), false);
});

test('a shape follows its image when it is cut and scaled', () => {
  assert.deepEqual(shapeMove(rect, -10, -20), { ...rect, x: 0, y: 0 });
  assert.deepEqual(shapeMove(arrow, 5, 5), { ...arrow, x1: 5, y1: 5, x2: 105, y2: 5 });
  const half = shapeScale(rect, 0.5, 0.5);
  assert.deepEqual([half.x, half.y, half.w, half.h, half.width], [5, 10, 15, 20, 1.5]);
  assert.equal(shapeScale(text, 2, 2).size, 40);
});

test('the SVG of a shape is the same for the page and the picture, but for what the pointer finds', () => {
  const plain = shapeSvg(rect);
  assert.match(plain, /^<g data-shape-id="a"><rect x="10" y="20" width="30" height="40" stroke="#e7000b" stroke-width="3"/);
  // what the pointer finds reaches beyond the line by what the page says (a few pixels of its screen)
  const hit = shapeSvg(rect, { isHitShown: true, hitReach: 2.5 });
  assert.ok(hit.includes('stroke="transparent" stroke-width="8"') && hit.endsWith(plain.slice('<g data-shape-id="a">'.length)));
  assert.ok(shapeSvg(rect, { isHitShown: true, hitReach: 20 }).includes('stroke="transparent" stroke-width="43"'));
  assert.ok(shapeSvg(arrow).includes('<polygon points="100,0 '));
  // what is typed never becomes markup
  const typed = shapeSvg(text);
  assert.ok(typed.includes('a &lt;b&gt; &amp; &quot;c&quot;') && typed.includes('見て') && !typed.includes('<b>'));
  assert.match(shapeListSvg([rect, arrow], 200, 100, { x: 10, y: 20 }), /^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" width="200" height="100" viewBox="10 20 200 100">/);
});

test('a text is outlined (a white edge and a shadow) unless it is plain', () => {
  const outlined = shapeSvg({ ...text, id: 'c 1' });
  assert.ok(outlined.includes('stroke="#ffffff" stroke-width="4"') && outlined.includes('paint-order="stroke"'), outlined);
  // the shadow is the text's own, named by its id made safe
  assert.ok(outlined.includes('<filter id="scap-shadow-c_1"') && outlined.includes('filter="url(#scap-shadow-c_1)"') && outlined.includes('<feDropShadow '));
  const plain = shapeSvg({ ...text, textStyle: 'plain' });
  assert.ok(!plain.includes('stroke=') && !plain.includes('filter') && plain.includes('font-weight="600"'), plain);
  // the pointer finds a text between its letters while it can be picked
  assert.ok(shapeSvg(text, { isHitShown: true }).includes('fill="transparent"') && !shapeSvg(text).includes('fill="transparent"'));
});

test('a text is set in the fonts of its own language, never patched from another', () => {
  assert.equal(textLangOf('見てください'), 'ja');
  assert.equal(textLangOf('编辑器之外'), 'zh');
  assert.equal(textLangOf('編集', 'ja'), 'ja');
  assert.equal(textLangOf('编辑', 'en'), 'zh');
  assert.equal(textLangOf('hello', 'en'), 'en');
  assert.equal(textLangOf('안녕'), 'ko');
  assert.ok(textFontOf('zh').startsWith("'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI'"));
  assert.ok(textFontOf('ja').startsWith("'Segoe UI', 'Hiragino Sans', 'Yu Gothic UI'"));
  // the language kept with the text names its fonts in the SVG, whatever the text holds
  assert.ok(shapeSvg({ ...text, text: '编辑', lang: 'zh' }).includes('Microsoft YaHei'));
  assert.ok(!shapeSvg({ ...text, text: '編集', lang: 'ja' }).includes('YaHei'));
});

test('a line drawn by hand is a curve through the middles of its stretches; a cut outline keeps its corners', () => {
  const pointList = [[0, 0], [10, 0], [10, 10], [20, 10.25]];
  assert.equal(pathOf(pointList, true), 'M0,0Q10,0 10,5Q10,10 15,10.13L20,10.25');
  assert.equal(pathOf(pointList), 'M0,0L10,0L10,10L20,10.25');
  assert.equal(pathOf([[0, 0], [5, 5]], true), 'M0,0L5,5');
  const pen = { id: 'p', kind: 'pen', pointList, color: '#000', width: 3 };
  assert.ok(shapeSvg({ ...pen, isSmooth: true }).includes('<path d="M0,0Q10,0 10,5'));
  assert.ok(shapeSvg(pen).includes('<polyline points="0,0 10,0 10,10 20,10.25"'));
});

test('a shape fitted to a box larger or smaller keeps the thickness of its lines', () => {
  const from = { x: 10, y: 20, w: 30, h: 40 };
  assert.deepEqual(shapeFit(rect, from, { x: 0, y: 0, w: 60, h: 20 }), { ...rect, x: 0, y: 0, w: 60, h: 20 });
  // one of several: moved and scaled with the box of all
  const both = shapeListBounds([rect, arrow]);
  assert.deepEqual(both, { x: 0, y: 0, w: 100, h: 60 });
  assert.deepEqual(shapeFit(arrow, both, { x: 0, y: 0, w: 50, h: 120 }), { ...arrow, x2: 50 });
  assert.deepEqual(shapeFit(rect, both, { x: 0, y: 0, w: 50, h: 120 }), { ...rect, x: 5, y: 40, w: 15, h: 80 });
  const pen = { id: 'p', kind: 'pen', pointList: [[0, 0], [10, 10]], color: '#000', width: 5, isSmooth: true };
  assert.deepEqual(shapeFit(pen, { x: 0, y: 0, w: 10, h: 10 }, { x: 0, y: 0, w: 20, h: 5 }).pointList, [[0, 0], [20, 5]]);
  assert.equal(shapeFit(pen, { x: 0, y: 0, w: 10, h: 10 }, { x: 0, y: 0, w: 20, h: 5 }).width, 5);
});

test('a text box made narrower breaks its lines; made larger in scale, its letters grow', () => {
  const words = { id: 't', kind: 'text', x: 0, y: 0, text: 'one two three four', color: '#000', size: 10 };
  // estimated without a page: 5.6 a letter, 10 a wide character
  assert.deepEqual(textLineListOf(words), ['one two three four']);
  const narrow = shapeFit(words, shapeBounds(words), { x: 0, y: 0, w: 60, h: 12.5 });
  assert.equal(narrow.size, 10);
  assert.equal(narrow.w, 60);
  assert.deepEqual(textLineListOf(narrow), ['one two', 'three four']);
  assert.equal(shapeBounds(narrow).h, 25);
  assert.ok(shapeSvg(narrow).includes('>three four</tspan>'));
  // a word wider than the line stands whole on its own line, its box as wide; wide characters break anywhere
  assert.deepEqual(textLineListOf({ ...words, text: 'ab abcdefghijkl cd', w: 30 }), ['ab', 'abcdefghijkl', 'cd']);
  assert.ok(Math.abs(shapeBounds({ ...words, text: 'ab abcdefghijkl cd', w: 30 }).w - 12 * 5.6) < 0.01);
  assert.deepEqual(textLineListOf({ ...words, text: '見てください', w: 30 }), ['見てく', 'ださい']);
  // the lines a person broke stay broken
  assert.deepEqual(textLineListOf({ ...words, text: 'one\ntwo three', w: 200 }), ['one', 'two three']);
  // scale: the letters twice as large with the box, a width it had too
  const larger = shapeFit({ ...words, w: 60 }, { x: 0, y: 0, w: 60, h: 25 }, { x: 0, y: 0, w: 120, h: 50 }, { textResize: 'scale', scale: 2 });
  assert.deepEqual([larger.size, larger.w], [20, 120]);
  assert.deepEqual(textLineListOf(larger), ['one two', 'three four']);
});
