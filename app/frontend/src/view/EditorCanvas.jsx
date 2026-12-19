// The image of the tab shown, with what is drawn over it (doc/scap_impl_ui.md#the-canvas): the image at
// its zoom on the grey ground of the editor, the shapes over it as SVG in the pixels of the image, the
// rectangle selected with its handles. Everything is done on the image itself:
//
//   Select      a drag on the image selects a rectangle (cut to it, copy it); a drag inside it moves it,
//               its handles resize it; a press on a shape selects it, a drag moves it
//   a shape     a drag draws it (Rectangle, Ellipse, Line, Arrow, Pen, Highlighter); a rectangle and an
//               ellipse take the fill of the bar
//   Lasso       a drag draws a line by hand; brought back to where it began (its start ringed as the
//               pointer nears it), it is closed there and then, an area taking the fill of the bar; let go
//               elsewhere, it stays an open line
//   Text        a press opens a field where the text will stand: Enter or Escape keeps it, Shift+Enter
//               breaks the line
//   Eraser      a drag erases what it passes over (draw/erase.js): a line cut where it passes, or a shape
//               whole; a circle of the eraser's size follows the pointer
//
// Shapes selected: a press on a shape selects it alone, Ctrl or Shift + a press adds it or takes it
// out, a drag on one of them moves them all. Handles stand on the box of what is selected: dragged,
// the shapes are made larger or smaller with it (Shift on a corner: its proportions kept), their lines
// as thick as they were; a line alone has a handle at each end. A text alone follows edit.textResize:
// its lines broken at the width of its box (handles on its sides), or its letters scaled with the box
// (handles on its corners). A double click on a text types it again. In everyday editing (edit.mode, the default) a press on a
// shape selects it whatever tool is in hand, but the eraser; a tool draws where nothing is drawn. In
// precise editing a tool draws wherever it is pressed, and Select alone selects.
//
// A shape is one element, drawn again only when it changed (ShapeNode): a move of the pointer that
// draws, moves or erases one shape leaves the others as they stand. A mosaic is a pattern of the SVG made
// of the image (draw/mosaic.js), one a size of its blocks, which the shapes painted with it name.
//
// A zoom of 1 is a pixel of the image on a pixel of the screen, whatever the scaling of the screen.
import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';
import { toJS } from 'mobx';
import Box from '@mui/material/Box';
import { eraseStep } from '../draw/erase.js';
import { mosaicOf } from '../draw/mosaic.js';
import {
  FILL_KIND_LIST, HIGHLIGHT_COLOR, mosaicDefs, mosaicSizeListOf, PAINT, pathOf, rectNormal, shapeBody, shapeBounds, shapeFit, shapeIdNew as idNew, shapeIsWorth, shapeListBounds, shapeMove, textEdgeOf, textFontOf,
  textLangOf, textLineListOf, textMeasureSet, TEXT_LINE,
} from '../draw/shape.js';
import { language, t } from '../i18n.js';
import { annotationSet, captureUrl, COLOR_LIST, store, zoomOf, zoomStep } from '../store.js';

const HANDLE_LIST = [['nw', 0, 0], ['n', 0.5, 0], ['ne', 1, 0], ['e', 1, 0.5], ['se', 1, 1], ['s', 0.5, 1], ['sw', 0, 1], ['w', 0, 0.5]];
const CURSOR_BY_HANDLE = { nw: 'nwse-resize', se: 'nwse-resize', ne: 'nesw-resize', sw: 'nesw-resize', n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize' };
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
// the smallest a box of shapes is made by its handles, in pixels of the image
const BOX_LEAST = 4;
// a lasso, in the page's own pixels: its start is ringed once the line came back nearer than NEAR, after
// it went farther; nearer than CLOSE, it is closed there
const LASSO_NEAR = 24;
const LASSO_CLOSE = 8;

// a text is measured as the page draws it (where its lines break, the box around it)
const measureContext = typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
if (measureContext) {
  textMeasureSet((line, size, font, weight) => {
    measureContext.font = `${weight} ${size}px ${font}`;
    return measureContext.measureText(line).width;
  });
}

// how many lines a text typed again shows, its lines broken at its width
const textRowCount = (typing) => textLineListOf({ kind: 'text', ...typing }).length;

// The box of shapes dragged by a handle: its sides where the pointer takes them, never smaller than
// BOX_LEAST nor turned over; isRatio: its proportions kept (by the way the pointer went farther). Answers
// { to, scale }: scale, how much larger it is (for letters scaled)
function boxResize(box, handle, dx, dy, isRatio) {
  let { x, y, w, h } = box;
  if (handle.includes('w')) { x += dx; w -= dx; }
  if (handle.includes('e')) w += dx;
  if (handle.includes('n')) { y += dy; h -= dy; }
  if (handle.includes('s')) h += dy;
  w = Math.max(BOX_LEAST, w);
  h = Math.max(BOX_LEAST, h);
  const isSide = handle.length === 1;
  let scale = isSide ? (handle === 'e' || handle === 'w' ? w / (box.w || 1) : h / (box.h || 1)) : Math.abs(dx) * box.h >= Math.abs(dy) * box.w ? w / (box.w || 1) : h / (box.h || 1);
  if (isRatio && box.w > 0 && box.h > 0) {
    scale = Math.max(scale, BOX_LEAST / Math.min(box.w, box.h));
    w = box.w * scale;
    h = box.h * scale;
  }
  if (handle.includes('w')) x = box.x + box.w - w;
  if (handle.includes('n')) y = box.y + box.h - h;
  if (isRatio && isSide) {
    // a side dragged keeping proportions: the other way grows about the middle
    if (handle === 'e' || handle === 'w') y = box.y + (box.h - h) / 2;
    else x = box.x + (box.w - w) / 2;
  }
  return { to: { x, y, w, h }, scale };
}

// a shape as it is drawn: the same shape (a shape is replaced, never changed in place) is not drawn again
const ShapeNode = memo(function ShapeNode({ shape, isHitShown, hitReach }) {
  return <g data-shape-id={shape.id} dangerouslySetInnerHTML={{ __html: shapeBody(shape, { isHitShown, hitReach }) }} />;
});
// how near a press must be to a line to find it, in pixels of the screen beyond its edge
const HIT_REACH = 5;

export const EditorCanvas = observer(function EditorCanvas({ capture, onMenu }) {
  const ground = useRef(null);
  const svg = useRef(null);
  const image = useRef(null);
  const drag = useRef(null);
  const ring = useRef(null);
  // the blocks of the mosaics shown, by their size: { url, width, height } (draw/mosaic.js)
  const [mosaicBySize, mosaicBySizeSet] = useState({});
  // the line of a lasso drawn has come back near where it began: it closes there
  const [isLassoNear, lassoNearSet] = useState(false);
  // a shape being drawn
  const [draft, draftSet] = useState(null);
  // the shapes as a drag leaves them so far (shapes moved, the eraser), written when it lets go
  const [preview, previewSet] = useState(null);
  const [typing, typingSet] = useState(null);
  const ratio = window.devicePixelRatio || 1;
  const zoom = zoomOf(capture);
  // the size of the image on the page, in the page's own unit
  const scale = zoom / ratio;
  const shown = { width: capture.width * scale, height: capture.height * scale };
  const selection = store.selectionById[capture.id] ?? null;
  const shapeList = capture.annotationList ?? [];
  const tool = store.tool;
  // a press on a shape selects it: with Select, and with any tool but the eraser in everyday editing
  const isShapePicked = tool === 'select' || (store.isEveryday && tool !== 'erase');

  useLayoutEffect(() => {
    const element = ground.current;
    if (!element) return undefined;
    const measure = () => { store.viewport = { width: element.clientWidth, height: element.clientHeight }; };
    measure();
    const observerOf = new ResizeObserver(measure);
    observerOf.observe(element);
    return () => observerOf.disconnect();
  }, []);

  // a tab changed: what was being drawn or typed belongs to the other image
  useEffect(() => { draftSet(null); previewSet(null); typingSet(null); lassoNearSet(false); drag.current = null; }, [capture.id, capture.imageVersion]);

  // the eraser put down while it is dragged (Escape): what it erased so far is not kept
  useEffect(() => {
    if (tool !== 'erase' && drag.current?.kind === 'erase') { drag.current = null; previewSet(null); }
  }, [tool]);

  // Ctrl + wheel zooms; the wheel alone scrolls
  useEffect(() => {
    const element = ground.current;
    if (!element) return undefined;
    const wheel = (event) => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      zoomStep(event.deltaY < 0 ? 1 : -1);
    };
    element.addEventListener('wheel', wheel, { passive: false });
    return () => element.removeEventListener('wheel', wheel);
  }, []);

  // where a pointer is, in the pixels of the image (whole pixels, inside it)
  const pointOf = (event) => {
    const box = svg.current.getBoundingClientRect();
    return {
      x: clamp(Math.round(((event.clientX - box.left) / box.width) * capture.width), 0, capture.width),
      y: clamp(Math.round(((event.clientY - box.top) / box.height) * capture.height), 0, capture.height),
    };
  };
  // the same, as exact as the pointer says it, outside the image too: where the eraser is
  const placeOf = (event, box = svg.current.getBoundingClientRect()) => ({
    x: ((event.clientX - box.left) / box.width) * capture.width,
    y: ((event.clientY - box.top) / box.height) * capture.height,
  });
  // a point of a line drawn by hand: inside the image, to a tenth of a pixel (never rounded to whole
  // pixels: a line through whole pixels shows their steps)
  const penPointOf = (place) => [clamp(Math.round(place.x * 10) / 10, 0, capture.width), clamp(Math.round(place.y * 10) / 10, 0, capture.height)];
  // the circle of the eraser stands where the pointer is, without the canvas being drawn again
  const ringShow = (place) => {
    if (!ring.current) return;
    if (place) ring.current.setAttribute('transform', `translate(${place.x} ${place.y})`);
    ring.current.setAttribute('visibility', place ? 'visible' : 'hidden');
  };
  // the eraser gone on to a place: the list is told only when a shape changed
  const eraseTo = (now, place) => {
    const answer = eraseStep(now.list, now.last, place, { size: store.style.eraser, mode: store.eraseMode, idNew });
    now.last = place;
    now.isWholePassed = now.isWholePassed || answer.isWholePassed;
    if (answer.shapeList !== now.list) {
      now.list = answer.shapeList;
      previewSet(answer.shapeList);
    }
  };
  const selectionSet = (rect) => {
    if (rect) store.selectionById[capture.id] = rect;
    else delete store.selectionById[capture.id];
  };

  const typingKeep = () => {
    if (!typing) return;
    const text = typing.text.replace(/\s+$/, '');
    typingSet(null);
    // a text typed again: changed where it stands, removed when it is emptied
    if (typing.id) {
      const list = toJS(shapeList);
      const old = list.find((shape) => shape.id === typing.id);
      if (!old || old.text === text) return;
      const changed = { ...old, text, lang: textLangOf(text, language.id) };
      annotationSet(capture, shapeIsWorth(changed) ? list.map((shape) => (shape.id === typing.id ? changed : shape)) : list.filter((shape) => shape.id !== typing.id));
      return;
    }
    const shape = { id: idNew(), kind: 'text', x: typing.x, y: typing.y, text, color: store.style.color, size: store.style.size, textStyle: store.style.textStyle, lang: textLangOf(text, language.id) };
    if (shapeIsWorth(shape)) annotationSet(capture, [...toJS(shapeList), shape]);
  };
  // a double click on a text: typed again where it stands, in its own style
  const textRetype = (event) => {
    if (!isShapePicked || typing) return;
    // what is under the pointer (the click itself goes to the canvas, which held the pointer)
    const idList = document.elementsFromPoint(event.clientX, event.clientY).map((element) => element.closest?.('[data-shape-id]')?.getAttribute('data-shape-id')).filter(Boolean);
    const shape = shapeList.find((one) => idList.includes(one.id) && one.kind === 'text');
    if (!shape) return;
    drag.current = null;
    previewSet(null);
    store.shapeIdSelectedList = [];
    typingSet({ id: shape.id, x: shape.x, y: shape.y, text: shape.text, w: shape.w, size: shape.size, color: shape.color, textStyle: shape.textStyle ?? 'outline', lang: shape.lang });
  };

  const pointerDown = (event) => {
    if (event.button !== 0) return;
    if (typing) { typingKeep(); return; }
    const point = pointOf(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    const isAdding = event.shiftKey || event.ctrlKey || event.metaKey;
    if (tool === 'erase') {
      const place = placeOf(event);
      const list = toJS(shapeList);
      drag.current = { kind: 'erase', last: place, base: list, list, isWholePassed: false };
      ringShow(place);
      eraseTo(drag.current, place);
      return;
    }
    // a handle of the shapes selected: they are made larger or smaller (a line: one end moved)
    const shapeHandle = event.target.closest?.('[data-shape-handle]')?.getAttribute('data-shape-handle');
    if (shapeHandle && store.shapeIdSelectedList.length) {
      const base = toJS(shapeList);
      const idSet = new Set(store.shapeIdSelectedList);
      const chosen = base.filter((shape) => idSet.has(shape.id));
      drag.current = { kind: 'shape-resize', handle: shapeHandle, start: point, box: shapeListBounds(chosen), base, list: base, idSet, single: chosen.length === 1 ? chosen[0] : null, isMoved: false };
      return;
    }
    const handle = event.target.closest?.('[data-handle]')?.getAttribute('data-handle');
    if (tool === 'select' && handle && selection) {
      drag.current = { kind: 'handle', handle, start: point, rect: rectNormal(selection) };
      return;
    }
    // a shape pressed: selected (alone, or added with Ctrl or Shift), and what is selected moved by a drag
    const shapeId = isShapePicked ? event.target.closest?.('[data-shape-id]')?.getAttribute('data-shape-id') : null;
    if (shapeId && shapeList.some((one) => one.id === shapeId)) {
      const idList = store.shapeIdSelectedList;
      if (isAdding && idList.includes(shapeId)) {
        store.shapeIdSelectedList = idList.filter((id) => id !== shapeId);
        event.currentTarget.releasePointerCapture(event.pointerId);
        return;
      }
      if (isAdding) store.shapeIdSelectedList = [...idList, shapeId];
      else if (!idList.includes(shapeId)) store.shapeIdSelectedList = [shapeId];
      const base = toJS(shapeList);
      drag.current = { kind: 'shape', start: point, idList: [...store.shapeIdSelectedList], base, list: base, pressedId: shapeId, isAdding, isMoved: false };
      return;
    }
    if (!isAdding) store.shapeIdSelectedList = [];
    if (tool === 'text') {
      typingSet({ x: point.x, y: point.y, text: '' });
      event.currentTarget.releasePointerCapture(event.pointerId);
      event.preventDefault();
      return;
    }
    if (tool !== 'select') {
      const { color, fill, mosaicSize } = store.style;
      const isArea = FILL_KIND_LIST.includes(tool);
      // no line is for an area with a fill alone; a mosaic's blocks are kept with what shows one
      const line = color === PAINT.none && !(isArea && fill !== PAINT.none) ? COLOR_LIST[0] : color;
      const base = { id: idNew(), kind: tool, color: line, width: store.style.width, ...(isArea ? { fill } : {}), ...(line === PAINT.mosaic || (isArea && fill === PAINT.mosaic) ? { mosaicSize } : {}) };
      const isHighlightLess = [PAINT.mosaic, PAINT.none, '#0a0a0a', '#ffffff'].includes(color);
      const shape = tool === 'line' || tool === 'arrow' ? { ...base, x1: point.x, y1: point.y, x2: point.x, y2: point.y }
        : tool === 'pen' ? { ...base, pointList: [penPointOf(placeOf(event))], isSmooth: true }
          : tool === 'lasso' ? { ...base, pointList: [penPointOf(placeOf(event))], isClosed: false, isSmooth: true }
            : tool === 'highlight' ? { ...base, x: point.x, y: point.y, w: 0, h: 0, color: isHighlightLess ? HIGHLIGHT_COLOR : color, mosaicSize: undefined }
              : { ...base, x: point.x, y: point.y, w: 0, h: 0 };
      if (shape.mosaicSize === undefined) delete shape.mosaicSize;
      drag.current = { kind: 'draw', start: point, isHand: tool === 'pen' || tool === 'lasso', shape, isAway: false };
      draftSet(shape);
      lassoNearSet(false);
      return;
    }
    const inside = selection ? rectNormal(selection) : null;
    if (inside && point.x >= inside.x && point.x <= inside.x + inside.w && point.y >= inside.y && point.y <= inside.y + inside.h) {
      drag.current = { kind: 'selection-move', start: point, rect: inside };
      return;
    }
    drag.current = { kind: 'selection', start: point };
    selectionSet(null);
  };

  const pointerMove = (event) => {
    const now = drag.current;
    if (store.tool === 'erase') {
      // every place the pointer was at since the last move, so a fast drag is followed closely
      const box = svg.current.getBoundingClientRect();
      const placeList = now?.kind === 'erase' ? (event.nativeEvent.getCoalescedEvents?.() ?? []).map((one) => placeOf(one, box)) : [];
      const place = placeOf(event, box);
      ringShow(place);
      if (now?.kind === 'erase') for (const one of placeList.length ? placeList : [place]) eraseTo(now, one);
      return;
    }
    if (!now) return;
    const point = pointOf(event);
    const [dx, dy] = [point.x - now.start.x, point.y - now.start.y];
    // a line drawn by hand takes every place the pointer was at since the last move, but those less than
    // a pixel of the screen from the last one (the jitter of a hand)
    const penPlaceList = now.kind === 'draw' && now.isHand
      ? (() => { const box = svg.current.getBoundingClientRect(); const list = event.nativeEvent.getCoalescedEvents?.() ?? []; return (list.length ? list : [event]).map((one) => penPointOf(placeOf(one, box))); })()
      : [];
    if (now.kind === 'draw' && now.shape.kind === 'lasso') {
      // a lasso: its points as a pen's; brought back to its start, closed there, and done
      const shape = now.shape;
      const pointList = [...shape.pointList];
      for (const one of penPlaceList) {
        const last = pointList[pointList.length - 1];
        if (Math.hypot(one[0] - last[0], one[1] - last[1]) >= 1 / scale) pointList.push(one);
      }
      const [first, last] = [pointList[0], pointList[pointList.length - 1]];
      const distance = Math.hypot(last[0] - first[0], last[1] - first[1]) * scale;
      if (distance > LASSO_NEAR) now.isAway = true;
      const isNear = now.isAway && distance <= LASSO_NEAR;
      if (isNear !== isLassoNear) lassoNearSet(isNear);
      if (now.isAway && distance <= LASSO_CLOSE && pointList.length > 2) {
        drag.current = null;
        draftSet(null);
        lassoNearSet(false);
        const closed = { ...shape, pointList, isClosed: true };
        if (shapeIsWorth(closed)) annotationSet(capture, [...toJS(shapeList), closed]);
        return;
      }
      if (pointList.length !== shape.pointList.length) {
        now.shape = { ...shape, pointList };
        draftSet(now.shape);
      }
      return;
    }
    if (now.kind === 'draw') {
      draftSet((shape) => {
        if (!shape) return shape;
        if (shape.kind === 'line' || shape.kind === 'arrow') {
          // Shift keeps a line level, upright or at 45°
          if (event.shiftKey) {
            const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
            const length = Math.hypot(dx, dy);
            return { ...shape, x2: Math.round(shape.x1 + Math.cos(angle) * length), y2: Math.round(shape.y1 + Math.sin(angle) * length) };
          }
          return { ...shape, x2: point.x, y2: point.y };
        }
        if (shape.kind === 'pen') {
          const pointList = [...shape.pointList];
          const step = 1 / scale;
          for (const one of penPlaceList) {
            const last = pointList[pointList.length - 1];
            if (Math.hypot(one[0] - last[0], one[1] - last[1]) >= step) pointList.push(one);
          }
          return pointList.length === shape.pointList.length ? shape : { ...shape, pointList };
        }
        // Shift keeps a rectangle square
        const side = Math.max(Math.abs(dx), Math.abs(dy));
        return event.shiftKey ? { ...shape, w: Math.sign(dx || 1) * side, h: Math.sign(dy || 1) * side } : { ...shape, w: dx, h: dy };
      });
    } else if (now.kind === 'selection') {
      selectionSet({ x: now.start.x, y: now.start.y, w: dx, h: dy });
    } else if (now.kind === 'selection-move') {
      selectionSet({ ...now.rect, x: clamp(now.rect.x + dx, 0, capture.width - now.rect.w), y: clamp(now.rect.y + dy, 0, capture.height - now.rect.h) });
    } else if (now.kind === 'handle') {
      let { x, y, w, h } = now.rect;
      if (now.handle.includes('w')) { x += dx; w -= dx; }
      if (now.handle.includes('e')) w += dx;
      if (now.handle.includes('n')) { y += dy; h -= dy; }
      if (now.handle.includes('s')) h += dy;
      selectionSet({ x, y, w, h });
    } else if (now.kind === 'shape-resize' && (dx || dy || now.isMoved)) {
      now.isMoved = true;
      if (now.handle === 'p1' || now.handle === 'p2') {
        // an end of a line: Shift keeps it level, upright or at 45° from the other end
        const line = now.single;
        const [ex, ey, ox, oy] = now.handle === 'p1' ? [line.x1, line.y1, line.x2, line.y2] : [line.x2, line.y2, line.x1, line.y1];
        let [x, y] = [ex + dx, ey + dy];
        if (event.shiftKey) {
          const angle = Math.round(Math.atan2(y - oy, x - ox) / (Math.PI / 4)) * (Math.PI / 4);
          const length = Math.hypot(x - ox, y - oy);
          [x, y] = [Math.round(ox + Math.cos(angle) * length), Math.round(oy + Math.sin(angle) * length)];
        }
        const moved = now.handle === 'p1' ? { ...line, x1: x, y1: y } : { ...line, x2: x, y2: y };
        now.list = now.base.map((shape) => (shape.id === line.id ? moved : shape));
      } else {
        const textResize = store.valueOf('edit.textResize') === 'scale' ? 'scale' : 'wrap';
        const isTextAlone = now.single?.kind === 'text';
        const { to, scale } = boxResize(now.box, now.handle, dx, dy, (isTextAlone && textResize === 'scale') || (event.shiftKey && now.handle.length === 2));
        now.list = now.base.map((shape) => (now.idSet.has(shape.id) ? shapeFit(shape, now.box, to, { textResize, scale }) : shape));
      }
      previewSet(now.list);
    } else if (now.kind === 'shape' && (dx || dy || now.isMoved)) {
      // the shapes selected follow the pointer; the others stay the same objects, not drawn again
      now.isMoved = true;
      const idSet = new Set(now.idList);
      now.list = now.base.map((shape) => (idSet.has(shape.id) ? shapeMove(shape, dx, dy) : shape));
      previewSet(now.list);
    }
  };

  const pointerUp = () => {
    const now = drag.current;
    drag.current = null;
    if (!now) return;
    if (now.kind === 'erase') {
      // one change, however long the drag: one step to undo
      previewSet(null);
      if (now.list !== now.base) annotationSet(capture, now.list);
      else if (now.isWholePassed) {
        store.noticeSet('info', t('A text, a highlighted area and a filled area are not cut: they are erased whole.'),
          { label: t('Whole shape'), act: () => { store.eraseMode = 'shape'; store.noticeSet(null); } });
      }
      return;
    }
    if (now.kind === 'draw') {
      const shape = draft;
      draftSet(null);
      lassoNearSet(false);
      // a lasso let go away from its start stays an open line: with no line, it would show nothing
      if (shape?.kind === 'lasso' && shape.color === PAINT.none && shape.pointList.length > 1) {
        store.noticeSet('info', t('An open lasso without a line shows nothing: draw back to where it began to close it.'));
        return;
      }
      if (shape && shapeIsWorth(shape)) annotationSet(capture, [...toJS(shapeList), ['pen', 'lasso', 'line', 'arrow'].includes(shape.kind) ? shape : { ...shape, ...rectNormal(shape) }]);
    } else if (now.kind === 'shape-resize') {
      if (now.isMoved) annotationSet(capture, now.list);
      previewSet(null);
    } else if (now.kind === 'shape') {
      if (now.isMoved) annotationSet(capture, now.list);
      // a press without a drag on one of many selected selects it alone
      else if (!now.isAdding && store.shapeIdSelectedList.length > 1) store.shapeIdSelectedList = [now.pressedId];
      previewSet(null);
    } else if (selection) {
      const rect = rectNormal(selection);
      selectionSet(rect.w >= 2 && rect.h >= 2 ? rect : null);
    }
  };

  // the shapes as they are seen: where a drag has them, with the one being drawn
  const drawnList = (preview ?? (draft ? [...shapeList, draft] : shapeList)).filter((shape) => shape.id !== typing?.id);
  // the mosaics they show, made of the image once it is loaded (each size once: draw/mosaic.js)
  const mosaicSizeKey = mosaicSizeListOf(drawnList).join(',');
  useEffect(() => {
    const element = image.current;
    if (!element || !mosaicSizeKey) return undefined;
    let isGone = false;
    const make = () => {
      if (isGone || !element.naturalWidth) return;
      mosaicBySizeSet(Object.fromEntries(mosaicSizeKey.split(',').map((size) => [size, mosaicOf(element, Number(size))])));
    };
    if (element.complete && element.naturalWidth) make();
    else element.addEventListener('load', make, { once: true });
    return () => { isGone = true; element.removeEventListener('load', make); };
  }, [mosaicSizeKey, capture.imageVersion]);
  const selectionRect = selection ? rectNormal(selection) : null;
  const selectedIdSet = new Set(store.shapeIdSelectedList);
  const selectedBoxList = selectedIdSet.size ? drawnList.filter((shape) => selectedIdSet.has(shape.id)).map((shape) => ({ id: shape.id, ...shapeBounds(shape) })) : [];
  // a size of the page said in the pixels of the image: lines and handles keep their size at any zoom
  const px = (value) => value / scale;
  // the handles of what is selected: on the box of the shapes (a frame of their own when they are many),
  // at the ends of a line alone, on the sides or the corners of a text alone
  const selectedList = selectedIdSet.size ? drawnList.filter((shape) => selectedIdSet.has(shape.id)) : [];
  const single = selectedList.length === 1 ? selectedList[0] : null;
  const isHandleShown = selectedList.length > 0 && isShapePicked && !typing && !draft && tool !== 'erase';
  const isLineAlone = single?.kind === 'line' || single?.kind === 'arrow';
  const shapeBox = isHandleShown && !isLineAlone ? shapeListBounds(selectedList) : null;
  const textResize = store.valueOf('edit.textResize') === 'scale' ? 'scale' : 'wrap';
  const shapeHandleList = !shapeBox ? []
    : single?.kind === 'text' ? HANDLE_LIST.filter(([name]) => (textResize === 'wrap' ? name === 'e' || name === 'w' : name.length === 2))
      : HANDLE_LIST;
  const handleDot = (key, name, cx, cy, cursor, title) => (
    <circle key={key} data-shape-handle={name} cx={cx} cy={cy} r={px(4.5)} fill="#ffffff" stroke="#2b7fff" strokeWidth={px(1.5)} style={{ cursor }}>
      {title ? <title>{title}</title> : null}
    </circle>
  );
  const isErase = tool === 'erase';
  // an eraser too small to be seen as a circle keeps the cross of the pointer
  const cursor = tool === 'select' ? 'default' : tool === 'text' ? 'text' : isErase && store.style.eraser * scale >= 10 ? 'none' : 'crosshair';
  // the text typed, drawn as it will be: its style, the fonts of its language
  const typingStyle = (() => {
    if (!typing) return null;
    // a text typed again keeps its own style; a new one takes the style chosen
    const { size, textStyle, color } = typing.id ? typing : store.style;
    const isPlain = textStyle === 'plain';
    return {
      font: `${isPlain ? 600 : 700} ${size * scale}px/${TEXT_LINE} ${textFontOf(typing.lang ?? textLangOf(typing.text, language.id))}`, color,
      ...(isPlain ? {} : { WebkitTextStroke: `${textEdgeOf(size) * scale}px #ffffff`, paintOrder: 'stroke fill', textShadow: `${size * 0.04 * scale}px ${size * 0.08 * scale}px ${size * 0.14 * scale}px rgba(0,0,0,0.45)` }),
    };
  })();

  return (
    <Box ref={ground} sx={{ flex: 1, minHeight: 0, minWidth: 0, overflow: 'auto', display: 'flex', bgcolor: (theme) => (theme.palette.mode === 'dark' ? '#2a2a2a' : '#c8c8c8'), '@media (prefers-color-scheme: dark)': { bgcolor: '#262626' } }}>
      <Box sx={{ position: 'relative', flex: 'none', m: 'auto', width: shown.width, height: shown.height, boxShadow: '0 0 0 1px rgba(0,0,0,0.25), 0 2px 10px rgba(0,0,0,0.25)', lineHeight: 0, bgcolor: '#ffffff' }}>
        <img ref={image} src={captureUrl(capture)} alt={capture.name} draggable={false} crossOrigin="anonymous"
          style={{ display: 'block', width: '100%', height: '100%', imageRendering: zoom >= 2 ? 'pixelated' : 'auto', userSelect: 'none' }} />
        <svg ref={svg} data-editor-canvas="" viewBox={`0 0 ${capture.width} ${capture.height}`} preserveAspectRatio="none"
          style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', overflow: 'hidden', touchAction: 'none', userSelect: 'none', WebkitUserSelect: 'none', cursor }}
          onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={pointerUp} onPointerCancel={pointerUp} onPointerLeave={() => { if (!drag.current) ringShow(null); }} onDoubleClick={textRetype}
          onContextMenu={(event) => { event.preventDefault(); if (!drag.current) onMenu?.({ x: event.clientX, y: event.clientY }); }}>
          <defs dangerouslySetInnerHTML={{ __html: mosaicDefs(mosaicBySize) }} />
          <g style={{ cursor: isShapePicked ? 'move' : undefined }}>
            {drawnList.map((shape) => <ShapeNode key={shape.id} shape={shape} isHitShown={isShapePicked} hitReach={Math.round((HIT_REACH / scale) * 10) / 10} />)}
          </g>
          {draft?.kind === 'lasso' ? (
            // where the lasso began: ringed, and its ring filled with the reach that closes it once the line comes near
            <g data-lasso-start="" pointerEvents="none">
              {/* a lasso of no line is followed by a dashed line while it is drawn: a person sees where it went */}
              {draft.color === PAINT.none ? (
                <>
                  <path d={pathOf(draft.pointList, true)} fill="none" stroke="#ffffff" strokeWidth={px(3)} strokeLinecap="round" strokeLinejoin="round" />
                  <path d={pathOf(draft.pointList, true)} fill="none" stroke="#2b7fff" strokeWidth={px(1.5)} strokeDasharray={`${px(5)} ${px(4)}`} strokeLinecap="round" strokeLinejoin="round" />
                </>
              ) : null}
              {isLassoNear ? <circle cx={draft.pointList[0][0]} cy={draft.pointList[0][1]} r={px(LASSO_CLOSE)} fill="rgba(43,127,255,0.18)" stroke="#2b7fff" strokeWidth={px(1)} strokeDasharray={`${px(3)} ${px(2)}`} /> : null}
              <circle cx={draft.pointList[0][0]} cy={draft.pointList[0][1]} r={px(isLassoNear ? 6 : 4.5)} fill={isLassoNear ? '#2b7fff' : '#ffffff'} stroke="#2b7fff" strokeWidth={px(1.5)} />
            </g>
          ) : null}
          {selectedBoxList.map((box) => (
            <rect key={box.id} data-selected-frame={box.id} x={box.x - px(4)} y={box.y - px(4)} width={box.w + px(8)} height={box.h + px(8)} fill="none" stroke="#2b7fff" strokeWidth={px(1)} strokeDasharray={`${px(4)} ${px(3)}`} pointerEvents="none" />
          ))}
          {shapeBox && selectedList.length > 1 ? (
            <rect data-selected-box="" x={shapeBox.x - px(7)} y={shapeBox.y - px(7)} width={shapeBox.w + px(14)} height={shapeBox.h + px(14)} fill="none" stroke="#2b7fff" strokeWidth={px(1)} pointerEvents="none" />
          ) : null}
          {shapeBox ? shapeHandleList.map(([name, fx, fy]) => {
            const margin = selectedList.length > 1 ? px(7) : px(4);
            const title = single?.kind === 'text' ? (textResize === 'wrap' ? t('Drag: where its lines break') : t('Drag: the size of its letters')) : '';
            return handleDot(name, name, shapeBox.x - margin + (shapeBox.w + 2 * margin) * fx, shapeBox.y - margin + (shapeBox.h + 2 * margin) * fy, CURSOR_BY_HANDLE[name], title);
          }) : null}
          {isHandleShown && isLineAlone ? [handleDot('p1', 'p1', single.x1, single.y1, 'move'), handleDot('p2', 'p2', single.x2, single.y2, 'move')] : null}
          {selectionRect ? (
            <g>
              {/* what is outside the rectangle is dimmed: what would be kept by a cut is what is bright */}
              <path fillRule="evenodd" fill="rgba(0,0,0,0.28)" pointerEvents="none"
                d={`M0 0H${capture.width}V${capture.height}H0Z M${selectionRect.x} ${selectionRect.y}H${selectionRect.x + selectionRect.w}V${selectionRect.y + selectionRect.h}H${selectionRect.x}Z`} />
              <rect x={selectionRect.x} y={selectionRect.y} width={selectionRect.w} height={selectionRect.h} fill="none" stroke="#ffffff" strokeWidth={px(1)} pointerEvents="none" />
              <rect x={selectionRect.x} y={selectionRect.y} width={selectionRect.w} height={selectionRect.h} fill="none" stroke="#111111" strokeWidth={px(1)} strokeDasharray={`${px(4)} ${px(4)}`} pointerEvents="none" />
              {tool === 'select' ? HANDLE_LIST.map(([name, fx, fy]) => (
                <circle key={name} data-handle={name} cx={selectionRect.x + selectionRect.w * fx} cy={selectionRect.y + selectionRect.h * fy} r={px(4.5)} fill="#ffffff" stroke="#111111" strokeWidth={px(1)} style={{ cursor: CURSOR_BY_HANDLE[name] }} />
              )) : null}
            </g>
          ) : null}
          {isErase ? (
            <g ref={ring} data-eraser="" visibility="hidden" pointerEvents="none">
              <circle r={store.style.eraser / 2} fill="rgba(255,255,255,0.25)" stroke="#ffffff" strokeWidth={px(3)} />
              <circle r={store.style.eraser / 2} fill="none" stroke="#111111" strokeWidth={px(1)} />
            </g>
          ) : null}
        </svg>
        {typing ? (
          <textarea autoFocus value={typing.text} rows={Math.max(1, typing.id ? textRowCount(typing) : typing.text.split('\n').length)} spellCheck={false}
            onChange={(event) => typingSet({ ...typing, text: event.target.value })}
            onBlur={typingKeep}
            onKeyDown={(event) => {
              event.stopPropagation();
              // Escape leaves the typing as Enter does: what is typed is kept
              if (event.nativeEvent.isComposing) return;
              if (event.key === 'Escape' || (event.key === 'Enter' && !event.shiftKey)) { event.preventDefault(); typingKeep(); }
            }}
            style={{
              position: 'absolute', left: typing.x * scale - 3, top: typing.y * scale - 2, minWidth: 80,
              // a text with a width of its own is typed at that width, its lines broken as they will be
              ...(typing.w > 0 ? { width: typing.w * scale + 8, whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' } : { width: `${Math.max(4, ...typing.text.split('\n').map((line) => line.length + 2))}em` }),
              maxWidth: shown.width - typing.x * scale,
              padding: '1px 2px', margin: 0, border: '1px dashed #2b7fff', outline: 'none', background: 'transparent', resize: 'none', overflow: 'hidden', caretColor: '#2b7fff',
              ...typingStyle,
            }} />
        ) : null}
      </Box>
    </Box>
  );
});
