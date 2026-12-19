// The compress mode's ways and levels (src/compress.js): what a candidate is called, its file's name,
// how much of the original it is, a level typed kept in its range.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { candidateKeyOf, levelListOf, levelNormal, percentOf, sizeScaledOf, suffixOf } from '../src/compress.js';

test('a candidate is named by its way, its level and its scale', () => {
  assert.equal(candidateKeyOf({ method: 'jpg', level: 60, scale: 1 }), 'jpg|60|1');
  assert.equal(suffixOf({ method: 'jpg', level: 60, scale: 1 }), 'q60');
  assert.equal(suffixOf({ method: 'webp', level: 80, scale: 0.5 }), 'q80_50pct');
  assert.equal(suffixOf({ method: 'png', level: 64, scale: 1 }), '64c');
  assert.equal(suffixOf({ method: 'png', level: 0, scale: 0.75 }), 'png_75pct');
  assert.deepEqual(sizeScaledOf(1001, 3, 0.5), { width: 501, height: 2 });
  assert.deepEqual(sizeScaledOf(3, 1, 0.25), { width: 1, height: 1 });
});

test('a level typed stands among the levels of the strip, within its range', () => {
  assert.deepEqual(levelListOf('jpg', 65), [95, 90, 85, 80, 70, 65, 60, 50, 40, 30, 20]);
  assert.deepEqual(levelListOf('jpg', 60), [95, 90, 85, 80, 70, 60, 50, 40, 30, 20]);
  assert.deepEqual(levelListOf('png', 48), [0, 256, 128, 64, 48, 32, 16, 8]);
  assert.equal(levelNormal('jpg', 140), 100);
  assert.equal(levelNormal('png', 1), 2);
  assert.equal(levelNormal('png', 0), 0);
  assert.equal(levelNormal('webp', 33.4), 33);
});

test('how much of the original a size is', () => {
  assert.equal(percentOf(250, 1000), '25%');
  assert.equal(percentOf(43, 1000), '4.3%');
  assert.equal(percentOf(10, 0), '');
});
