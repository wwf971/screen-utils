// The words of the pages (src/i18n.js): every text drawn has its Japanese and its Chinese. The texts
// are found where they are written: t('…') in the pages, the labels of the menus and the toolbar, the
// titles of the commands (core/src/command.rs) and the keys of the config (core/src/config.rs).
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { JA_COMPONENTS } from '@wwf971/react-comp-misc/mui/i18n-ja.js';
import { ZH_COMPONENTS } from '@wwf971/react-comp-misc/mui/i18n-zh.js';
import { JA } from '../src/i18n-ja.js';
import { ZH } from '../src/i18n-zh.js';

const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.join(here, '..', 'src');
const core = path.join(here, '..', '..', '..', 'core', 'src');
const read = (file) => fs.readFileSync(file, 'utf8');

function wordList() {
  const found = new Set();
  const add = (text) => found.add(text.replace(/\\'/g, "'").replace(/\\"/g, '"'));
  const fileList = fs.readdirSync(src, { recursive: true }).map(String).filter((name) => /\.jsx?$/.test(name) && !/i18n|overlay|record|countdown/.test(name));
  for (const name of fileList) {
    const text = read(path.join(src, name));
    for (const match of text.matchAll(/\bt\(\s*'((?:[^'\\]|\\.)*)'/g)) add(match[1]);
    for (const match of text.matchAll(/(?:entry|button)\('[^']+',\s*'((?:[^'\\]|\\.)*)'/g)) add(match[1]);
    for (const match of text.matchAll(/(?:entry|button)\('[^']+',\s*[^,?]+\?\s*'([^']*)'\s*:\s*'([^']*)'/g)) { add(match[1]); add(match[2]); }
    for (const match of text.matchAll(/title: '([^']+)'/g)) add(match[1]);
    for (const match of text.matchAll(/\['[a-z/]+', '([A-Z][A-Za-z ]+)'[,\]]/g)) add(match[1]);
    for (const match of text.matchAll(/\['[^']+', '([a-z][^']+)'\]/g)) add(match[1]);
  }
  for (const match of read(path.join(core, 'command.rs')).matchAll(/command\("[^"]+", "([^"]+)", "([^"]+)"/g)) { add(match[1]); add(match[2]); }
  for (const match of read(path.join(core, 'config.rs')).matchAll(/"label": "([^"]+)"/g)) add(match[1]);
  for (const match of read(path.join(core, 'config.rs')).matchAll(/"description": "((?:[^"\\]|\\.)*)"/g)) add(match[1]);
  // what the window says in the editor (app/src-tauri/src/main.rs: notice)
  for (const match of read(path.join(here, '..', '..', 'src-tauri', 'src', 'main.rs')).matchAll(/notice\(app, "success", "([^"]+)"/g)) add(match[1]);
  return [...found];
}

test('every word of the pages has its Japanese and its Chinese', () => {
  const list = wordList();
  assert.ok(list.length > 150, `only ${list.length} words found: the pages are read wrong`);
  assert.deepEqual(list.filter((text) => JA[text] === undefined), [], 'no Japanese');
  assert.deepEqual(list.filter((text) => ZH[text] === undefined), [], 'no Chinese');
});

test('a translation keeps the values of its text', () => {
  for (const [name, dictionary] of [['ja', JA], ['zh', ZH]]) {
    for (const [text, said] of Object.entries(dictionary)) {
      const valueList = (one) => [...one.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
      assert.deepEqual(valueList(said), valueList(text), `${name}: ${text}`);
    }
  }
});

test('the words the components of the kit draw have their Chinese as they have their Japanese', () => {
  assert.deepEqual(Object.keys(ZH_COMPONENTS).sort(), Object.keys(JA_COMPONENTS).sort());
  const valueList = (one) => [...one.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
  for (const [text, said] of Object.entries(ZH_COMPONENTS)) assert.deepEqual(valueList(said), valueList(text), text);
});
