import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const { reactCompMiscLocate, reactDocLocate } = createRequire(import.meta.url)('../../script-build/locate.js');

export async function resolve(specifier, context, nextResolve) {
  if (specifier === '@react-doc/hotkey') return { url: pathToFileURL(path.join(reactDocLocate(), 'main', 'frontend', 'src', 'lib', 'doc-hotkey.js')).href, shortCircuit: true };
  const kit = /^@wwf971\/react-comp-misc\/(mui|mobx)\/(.+)$/.exec(specifier);
  if (kit) return { url: pathToFileURL(path.join(reactCompMiscLocate(), kit[1], kit[2])).href, shortCircuit: true };
  return nextResolve(specifier, context);
}
