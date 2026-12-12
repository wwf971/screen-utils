// The keys of the editor (doc/scap_impl_hotkey.md): the maps the core hands (the default keys of the
// app, then what a person changed) stacked and resolved by react-doc's own module, so a key means here
// what it means in a keyboard map of any react-doc page. A key pressed in the window runs the command
// it is bound to; a key of the whole system (when: global) is the window's to run, wherever the focus is.
import { hotkeyFormat, hotkeyLabelByApiBuild, hotkeyParse, hotkeyResolve, hotkeyStrokeFromEvent, hotkeyStrokeHasModifier, hotkeyStrokeText, hotkeyTableBuild } from '@react-doc/hotkey';
import { isWindow } from './api.js';

export const WHEN_GLOBAL = 'global';

export function tableBuild(hotkey) {
  return hotkeyTableBuild((hotkey.mapList ?? []).map((map) => ({ id: map.id, source: map.source, bindingList: map.bindingList })), { isMac: hotkey.isMac });
}

// the key a keyboard event is, in the grammar of the maps ('' for a modifier held alone)
export function keyOfEvent(event) {
  const stroke = hotkeyStrokeFromEvent(event);
  return stroke ? hotkeyStrokeText(stroke) : '';
}

export const keyLabel = (key, isMac = false) => hotkeyFormat(key, { isMac });
export const keyCanonical = (key, isMac = false) => hotkeyParse(key, { isMac }).text;

// the key shown beside a command in a menu: Map(api -> label)
export function labelByApi(table, isMac) {
  return hotkeyLabelByApiBuild(table, { isMac, contextKeyByName: { global: true, textFocused: false } });
}

// what the maps bind now, command by command: { [api]: [{ key, isGlobal, when }] }, a key under the
// command of its topmost binding
export function keyListByApi(table) {
  const out = {};
  // in the order the maps say them: the first key of a command is the one written first
  for (const binding of table.bindingList) {
    if (binding.api === null || table.bindingListByKey.get(binding.keyText)?.[0] !== binding) continue;
    (out[binding.api] ??= []).push({ key: binding.keyText, isGlobal: binding.whenText === WHEN_GLOBAL, when: binding.whenText });
  }
  return out;
}

// the map of a person's own keys that makes the stack say `wanted` ({ [api]: [{ key, isGlobal }] }) over
// the default map: what the default binds and is no longer wanted is unbound, what is wanted and the
// default does not bind is bound. A key kept in the window keeps the condition the default gave its command
export function ownBindingList(defaultMap, wanted, isMac) {
  const defaultList = (defaultMap?.bindingList ?? []).map((binding) => ({ key: keyCanonical(binding.key, isMac), api: binding.api, when: binding.when ?? '' }));
  const whenOfApi = (api) => defaultList.find((binding) => binding.api === api && binding.when !== WHEN_GLOBAL)?.when ?? '';
  const wantedList = Object.entries(wanted).flatMap(([api, keyList]) => keyList.filter((one) => one.key).map((one) => ({ key: one.key, api, when: one.isGlobal ? WHEN_GLOBAL : whenOfApi(api) })));
  const same = (a, b) => a.key === b.key && a.api === b.api && a.when === b.when;
  const out = [];
  for (const binding of defaultList) {
    if (wantedList.some((one) => same(one, binding))) continue;
    // a wanted binding of the same key stands over it already
    if (!wantedList.some((one) => one.key === binding.key)) out.push({ key: binding.key, api: null });
  }
  for (const binding of wantedList) {
    if (!defaultList.some((one) => same(one, binding))) out.push(binding.when ? binding : { key: binding.key, api: binding.api });
  }
  return out;
}

// A row of the table of keys found by what is typed (the settings, doc/scap_impl_hotkey.md#the-settings):
// every word in one of its names (as shown, in English, its group, its command), or the text one of its
// keys however it is written: "Ctrl+Shift+T", "ctrl shift t" and "ctrl+shift+t" find the same key.
// nameList: the names of the row; keyList: its keys, each as written and as shown. isMac: the text read
// as a key of the grammar too (cmd+d, mod+d, ctrl+d each as this machine means it), found exactly
export function keyRowMatches(text, { nameList, keyList }, isMac = false) {
  const wordList = String(text ?? '').toLowerCase().split(/\s+/).filter(Boolean);
  if (!wordList.length) return true;
  const name = nameList.join(' ').toLowerCase();
  if (wordList.every((word) => name.includes(word))) return true;
  const canonical = (said) => { try { return keyCanonical(String(said).trim(), isMac); } catch { return ''; } };
  const asKey = canonical(text);
  if (asKey && keyList.some((key) => canonical(key) === asKey)) return true;
  const squeeze = (said) => String(said ?? '').toLowerCase().replace(/[\s+]/g, '');
  const said = squeeze(text);
  return keyList.some((key) => squeeze(key) === said || (said.length > 1 && squeeze(key).startsWith(said)));
}

// the listener of the window: every key pressed is offered to the maps. commandRun(api, params) runs
// a command; context() says what holds now ({ textFocused, dialogOpen })
export function listenerMake({ tableGet, commandRun, context }) {
  let chord = null;
  return (event) => {
    if (event.defaultPrevented || event.isComposing) return;
    const stroke = hotkeyStrokeFromEvent(event);
    if (!stroke) return;
    const now = context();
    if (now.dialogOpen) return;
    // a plain key belongs to the text while something is typed
    if (now.textFocused && !hotkeyStrokeHasModifier(stroke)) return;
    const table = tableGet();
    const strokeText = hotkeyStrokeText(stroke);
    const keyText = chord && Date.now() - chord.at < 2000 ? `${chord.text} ${strokeText}` : strokeText;
    chord = null;
    // in a browser no system runs the keys of the whole system: they answer in the page
    const resolved = hotkeyResolve(table, keyText, { contextKeyByName: { ...now, global: !isWindow } });
    if (resolved) {
      event.preventDefault();
      event.stopPropagation();
      commandRun(resolved.binding.api, resolved.binding.params);
      return;
    }
    if (table.isChordPrefix(strokeText)) {
      chord = { text: strokeText, at: Date.now() };
      event.preventDefault();
    }
  };
}
