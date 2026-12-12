// The image of the tab shown, with what is drawn over it (doc/scap_impl_ui.md#the-canvas): the image at
// its zoom on the grey ground of the editor, the shapes over it as SVG in the pixels of the image, the
// rectangle selected with its handles. Everything is done on the image itself:
//
//   Select      a drag on the image selects a rectangle (cut to it, copy it); a drag inside it moves it,
//               its handles resize it; a press on a shape selects it, a drag moves it
//   a shape     a drag draws it (Rectangle, Ellipse, Line, Arrow, Pen, Highlighter)
//   Text        a press opens a field where the text will stand: Enter keeps it, Shift+Enter breaks the
//               line, Escape drops it
//   Eraser      a drag erases what it passes over (draw/erase.js): a line cut where it passes, or a shape
//               whole; a circle of the eraser's size follows the pointer
//
// Shapes selected: a press on a shape selects it alone, Ctrl or Shift + a press adds it or takes it
// out, a drag on one of them moves them all. In everyday editing (edit.mode, the default) a press on a
// shape selects it whatever tool is in hand, but the eraser; a tool draws where nothing is drawn. In
// precise editing a tool draws wherever it is pressed, and Select alone selects.
//
// A shape is one element, drawn again only when it changed (ShapeNode): a move of the pointer that
// draws, moves or erases one shape leaves the others as they stand.
//
// A zoom of 1 is a pixel of the image on a pixel of the screen, whatever the scaling of the screen.
import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { observer } from 'mobx-react-lite';
import { toJS } from 'mobx';
import Box from '@mui/material/Box';
import { eraseStep } from '../draw/erase.js';
import { rectNormal, shapeBody, shapeBounds, shapeIdNew as idNew, shapeIsWorth, shapeMove, textEdgeOf, textFontOf, textLangOf, TEXT_LINE } from '../draw/shape.js';
import { language, t } from '../i18n.js';
import { annotationSet, captureUrl, store, zoomOf, zoomStep } from '../store.js';

const HANDLE_LIST = [['nw', 0, 0], ['n', 0.5, 0], ['ne', 1, 0], ['e', 1, 0.5], ['se', 1, 1], ['s', 0.5, 1], ['sw', 0, 1], ['w', 0, 0.5]];
const CURSOR_BY_HANDLE = { nw: 'nwse-resize', se: 'nwse-resize', ne: 'nesw-resize', sw: 'nesw-resize', n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize' };
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

// a shape as it is drawn: the same shape (a shape is replaced, never changed in place) is not drawn again
const ShapeNode = memo(function ShapeNode({ shape, isHitShown }) {
  return <g data-shape-id={shape.id} dangerouslySetInnerHTML={{ __html: shapeBody(shape, { isHitShown }) }} />;
});

export const EditorCanvas = observer(function EditorCanvas({ capture, onMenu }) {
  const ground = useRef(null);
  const svg = useRef(null);
  const drag = useRef(null);
  const ring = useRef(null);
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
  useEffect(() => { draftSet(null); previewSet(null); typingSet(null); drag.current = null; }, [capture.id, capture.imageVersion]);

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
    const shape = { id: idNew(), kind: 'text', x: typing.x, y: typing.y, text, color: store.style.color, size: store.style.size, textStyle: store.style.textStyle, lang: textLangOf(text, language.id) };
    typingSet(null);
    if (shapeIsWorth(shape)) annotationSet(capture, [...toJS(shapeList), shape]);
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
      const base = { id: idNew(), kind: tool, color: store.style.color, width: store.style.width };
      const shape = tool === 'line' || tool === 'arrow' ? { ...base, x1: point.x, y1: point.y, x2: point.x, y2: point.y }
        : tool === 'pen' ? { ...base, pointList: [penPointOf(placeOf(event))], isSmooth: true }
          : tool === 'highlight' ? { ...base, x: point.x, y: point.y, w: 0, h: 0, color: store.style.color === '#0a0a0a' || store.style.color === '#ffffff' ? '#f5c400' : store.style.color }
            : { ...base, x: point.x, y: point.y, w: 0, h: 0 };
      drag.current = { kind: 'draw', start: point };
      draftSet(shape);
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
    const penPlaceList = now.kind === 'draw' && store.tool === 'pen'
      ? (() => { const box = svg.current.getBoundingClientRect(); const list = event.nativeEvent.getCoalescedEvents?.() ?? []; return (list.length ? list : [event]).map((one) => penPointOf(placeOf(one, box))); })()
      : [];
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
        store.noticeSet('info', t('A text and a highlighted area are not cut: they are erased whole.'),
          { label: t('Whole shape'), act: () => { store.eraseMode = 'shape'; store.noticeSet(null); } });
      }
      return;
    }
    if (now.kind === 'draw') {
      const shape = draft;
      draftSet(null);
      if (shape && shapeIsWorth(shape)) annotationSet(capture, [...toJS(shapeList), shape.kind === 'pen' || shape.kind === 'line' || shape.kind === 'arrow' ? shape : { ...shape, ...rectNormal(shape) }]);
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
  const drawnList = preview ?? (draft ? [...shapeList, draft] : shapeList);
  const selectionRect = selection ? rectNormal(selection) : null;
  const selectedIdSet = new Set(store.shapeIdSelectedList);
  const selectedBoxList = selectedIdSet.size ? drawnList.filter((shape) => selectedIdSet.has(shape.id)).map((shape) => ({ id: shape.id, ...shapeBounds(shape) })) : [];
  // a size of the page said in the pixels of the image: lines and handles keep their size at any zoom
  const px = (value) => value / scale;
  const isErase = tool === 'erase';
  // an eraser too small to be seen as a circle keeps the cross of the pointer
  const cursor = tool === 'select' ? 'default' : tool === 'text' ? 'text' : isErase && store.style.eraser * scale >= 10 ? 'none' : 'crosshair';
  // the text typed, drawn as it will be: its style, the fonts of its language
  const typingStyle = (() => {
    if (!typing) return null;
    const { size, textStyle, color } = store.style;
    const isPlain = textStyle === 'plain';
    return {
      font: `${isPlain ? 600 : 700} ${size * scale}px/${TEXT_LINE} ${textFontOf(textLangOf(typing.text, language.id))}`, color,
      ...(isPlain ? {} : { WebkitTextStroke: `${textEdgeOf(size) * scale}px #ffffff`, paintOrder: 'stroke fill', textShadow: `${size * 0.04 * scale}px ${size * 0.08 * scale}px ${size * 0.14 * scale}px rgba(0,0,0,0.45)` }),
    };
  })();

  return (
    <Box ref={ground} sx={{ flex: 1, minHeight: 0, minWidth: 0, overflow: 'auto', display: 'flex', bgcolor: (theme) => (theme.palette.mode === 'dark' ? '#2a2a2a' : '#c8c8c8'), '@media (prefers-color-scheme: dark)': { bgcolor: '#262626' } }}>
      <Box sx={{ position: 'relative', flex: 'none', m: 'auto', width: shown.width, height: shown.height, boxShadow: '0 0 0 1px rgba(0,0,0,0.25), 0 2px 10px rgba(0,0,0,0.25)', lineHeight: 0, bgcolor: '#ffffff' }}>
        <img src={captureUrl(capture)} alt={capture.name} draggable={false} crossOrigin="anonymous"
          style={{ display: 'block', width: '100%', height: '100%', imageRendering: zoom >= 2 ? 'pixelated' : 'auto', userSelect: 'none' }} />
        <svg ref={svg} data-editor-canvas="" viewBox={`0 0 ${capture.width} ${capture.height}`} preserveAspectRatio="none"
          style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', overflow: 'hidden', touchAction: 'none', userSelect: 'none', WebkitUserSelect: 'none', cursor }}
          onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={pointerUp} onPointerCancel={pointerUp} onPointerLeave={() => { if (!drag.current) ringShow(null); }}
          onContextMenu={(event) => { event.preventDefault(); if (!drag.current) onMenu?.({ x: event.clientX, y: event.clientY }); }}>
          <g style={{ cursor: isShapePicked ? 'move' : undefined }}>
            {drawnList.map((shape) => <ShapeNode key={shape.id} shape={shape} isHitShown={isShapePicked} />)}
          </g>
          {selectedBoxList.map((box) => (
            <rect key={box.id} data-selected-frame={box.id} x={box.x - px(4)} y={box.y - px(4)} width={box.w + px(8)} height={box.h + px(8)} fill="none" stroke="#2b7fff" strokeWidth={px(1)} strokeDasharray={`${px(4)} ${px(3)}`} pointerEvents="none" />
          ))}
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
          <textarea autoFocus value={typing.text} rows={Math.max(1, typing.text.split('\n').length)} spellCheck={false}
            onChange={(event) => typingSet({ ...typing, text: event.target.value })}
            onBlur={typingKeep}
            onKeyDown={(event) => {
              event.stopPropagation();
              if (event.key === 'Escape') { event.preventDefault(); typingSet(null); }
              if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) { event.preventDefault(); typingKeep(); }
            }}
            style={{
              position: 'absolute', left: typing.x * scale - 3, top: typing.y * scale - 2, minWidth: 80, width: `${Math.max(4, ...typing.text.split('\n').map((line) => line.length + 2))}em`, maxWidth: shown.width - typing.x * scale,
              padding: '1px 2px', margin: 0, border: '1px dashed #2b7fff', outline: 'none', background: 'transparent', resize: 'none', overflow: 'hidden', caretColor: '#2b7fff',
              ...typingStyle,
            }} />
        ) : null}
      </Box>
    </Box>
  );
});
