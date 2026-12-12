// The keys (doc/scap_impl_hotkey.md): the grammar the page reads with (react-doc's module) held to the
// cases the core is held to, and the map of a person's own keys built from what the settings want.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import { hotkeyParse } from '@react-doc/hotkey';
import { keyListByApi, ownBindingList, tableBuild } from '../src/hotkey.js';

const cases = JSON.parse(fs.readFileSync(new URL('../../../core/tests/fixture/hotkey-case.json', import.meta.url), 'utf8'));

test('every case is read as the core reads it', () => {
  for (const one of cases.caseList) {
    const parsed = hotkeyParse(one.key, { isMac: one.isMac === true });
    assert.equal(parsed.message ? null : parsed.text, one.text, JSON.stringify(one.key));
  }
});

const defaultMap = { id: 'default', bindingList: [
  { key: 'alt+q', api: 'capture/region', when: 'global' },
  { key: 'mod+s', api: 'file/save' },
  { key: 'mod+z', api: 'edit/undo', when: '!textFocused' },
  { key: 'mod+y', api: 'edit/redo', when: '!textFocused' },
  { key: 'mod+shift+z', api: 'edit/redo', when: '!textFocused' },
  { key: 'mod+shift+t', api: 'tab/restore' },
] };

test('what the default map binds is what the settings show, and wanting it again writes nothing', () => {
  const wanted = keyListByApi(tableBuild({ mapList: [defaultMap], isMac: false }));
  assert.deepEqual(wanted['capture/region'], [{ key: 'alt+q', isGlobal: true, when: 'global' }]);
  assert.deepEqual(wanted['edit/redo'].map((one) => one.key), ['ctrl+y', 'ctrl+shift+z']);
  assert.deepEqual(ownBindingList(defaultMap, wanted, false), []);
});

test('a key changed unbinds the default one and binds the new one; the stack then says what was wanted', () => {
  const wanted = keyListByApi(tableBuild({ mapList: [defaultMap], isMac: false }));
  wanted['capture/region'] = [{ key: 'ctrl+alt+a', isGlobal: true }];
  wanted['tab/restore'] = [{ key: 'alt+z', isGlobal: false }];
  // undo takes the key redo had: no unbinding is needed, the new binding stands over it
  wanted['edit/undo'] = [{ key: 'ctrl+z', isGlobal: false }, { key: 'ctrl+y', isGlobal: false }];
  wanted['edit/redo'] = [{ key: 'ctrl+shift+z', isGlobal: false }];
  wanted['file/save'] = [];
  const own = ownBindingList(defaultMap, wanted, false);
  assert.deepEqual(own, [
    { key: 'alt+q', api: null },
    { key: 'ctrl+s', api: null },
    { key: 'ctrl+shift+t', api: null },
    { key: 'ctrl+alt+a', api: 'capture/region', when: 'global' },
    { key: 'ctrl+y', api: 'edit/undo', when: '!textFocused' },
    { key: 'alt+z', api: 'tab/restore' },
  ]);
  const after = keyListByApi(tableBuild({ mapList: [defaultMap, { id: 'main', bindingList: own }], isMac: false }));
  assert.deepEqual(after['capture/region'], [{ key: 'ctrl+alt+a', isGlobal: true, when: 'global' }]);
  assert.deepEqual(after['tab/restore'].map((one) => one.key), ['alt+z']);
  assert.deepEqual(after['edit/undo'].map((one) => one.key).sort(), ['ctrl+y', 'ctrl+z']);
  assert.deepEqual(after['edit/redo'].map((one) => one.key), ['ctrl+shift+z']);
  assert.equal(after['file/save'], undefined);
});
