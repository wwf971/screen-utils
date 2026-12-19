// The compress mode (doc/scap_impl_ui.md#compressed): a picture made smaller in several ways, each a
// candidate looked at as large as one likes before one is saved. Pure: the ways, their levels, what a
// candidate is called, how much of the original it is.
//
//   a way (method)   jpg     JPEG, its quality (1 to 100)        made by the page (the browser's encoder)
//                    webp    WebP, its quality (1 to 100)        made by the page
//                    png     PNG of fewer colors (2 to 256; 0: all of them, nothing lost)   made by the core
//   a scale          the share of the pixels kept on each side (1, 0.75, … 0.25), with any way
//
// A candidate is { method, level, scale }; its key names it in the cache of what was made.

export const METHOD_LIST = ['jpg', 'webp', 'png'];
export const LEVEL_LIST_BY_METHOD = {
  jpg: [95, 90, 85, 80, 70, 60, 50, 40, 30, 20],
  webp: [95, 90, 85, 80, 70, 60, 50, 40, 30, 20],
  // 0: all the colors (a PNG of the picture, nothing lost)
  png: [0, 256, 128, 64, 32, 16, 8],
};
export const LEVEL_RANGE_BY_METHOD = { jpg: { min: 1, max: 100 }, webp: { min: 1, max: 100 }, png: { min: 2, max: 256 } };
export const SCALE_LIST = [1, 0.75, 0.67, 0.5, 0.33, 0.25];
// the level a way starts at
export const LEVEL_FIRST_BY_METHOD = { jpg: 80, webp: 80, png: 64 };
export const MIME_BY_METHOD = { jpg: 'image/jpeg', webp: 'image/webp', png: 'image/png' };

export const candidateKeyOf = ({ method, level, scale }) => `${method}|${level}|${scale}`;

// the size of a candidate's picture: its sides scaled, never under a pixel
export const sizeScaledOf = (width, height, scale) => ({ width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) });

// how much of the original a size is, in whole percents (a tenth under 10 %)
export function percentOf(size, original) {
  if (!(size > 0) || !(original > 0)) return '';
  const percent = (size / original) * 100;
  return `${percent < 10 ? Math.round(percent * 10) / 10 : Math.round(percent)}%`;
}

// what a file of a candidate is called after the capture's name: name_q60, name_64c, name_png_50pct
export function suffixOf({ method, level, scale }) {
  const part = method === 'png' ? (level ? `${level}c` : 'png') : `q${level}`;
  return scale === 1 ? part : `${part}_${Math.round(scale * 100)}pct`;
}

// the levels a strip shows for a way: its own, and the one chosen when it is none of them
export function levelListOf(method, chosenLevel) {
  const list = LEVEL_LIST_BY_METHOD[method] ?? [];
  if (chosenLevel === undefined || list.includes(chosenLevel)) return list;
  // the chosen one stands among them, in order
  return method === 'png'
    ? [...list.filter((level) => level === 0 || level > chosenLevel), chosenLevel, ...list.filter((level) => level !== 0 && level < chosenLevel)]
    : [...list.filter((level) => level > chosenLevel), chosenLevel, ...list.filter((level) => level < chosenLevel)];
}

// a level typed, kept within its way's range (0 is a PNG of all colors)
export function levelNormal(method, level) {
  const range = LEVEL_RANGE_BY_METHOD[method];
  const value = Math.round(Number(level));
  if (method === 'png' && value === 0) return 0;
  if (!Number.isFinite(value)) return LEVEL_FIRST_BY_METHOD[method];
  return Math.min(range.max, Math.max(range.min, value));
}
