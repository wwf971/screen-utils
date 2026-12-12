// Where what the pages are built of is, found before anything is built (doc/scap_impl_build.md#what-the-pages-take):
//
//   react-comp-misc   the Material UI kit every page is drawn with. SCAP_REACT_COMP_MISC, else the
//                     checkout beside the year folders ({workspace}/2025/react-comp-misc), else the copy
//                     react-doc itself uses (the link of its frontend's dependency)
//   react-doc         the grammar of its keyboard maps (one pure module of its source). SCAP_REACT_DOC,
//                     else the checkout ({workspace}/2026/react-doc)
const fs = require('node:fs');
const path = require('node:path');

const APP_DIR = path.join(__dirname, '..');
// screen-capture/main/app -> the folder holding the repositories of the apps -> the year -> the workspace
const WORKSPACE_DIR = path.join(APP_DIR, '..', '..', '..', '..', '..');

function locate(what, why, envName, candidateList, markFile) {
  const env = process.env[envName];
  const list = [...(env ? [path.resolve(env)] : []), ...candidateList];
  const found = list.find((dir) => fs.existsSync(path.join(dir, markFile)));
  if (found) return fs.realpathSync(found);
  throw new Error(`${what} is not found (${why}). Tried, in order:\n${list.map((dir) => `  ${dir}`).join('\n')}\nSet ${envName} to its folder.`);
}

const reactCompMiscLocate = () => locate('react-comp-misc', 'the pages are drawn with its Material UI kit', 'SCAP_REACT_COMP_MISC', [
  path.join(WORKSPACE_DIR, '2025', 'react-comp-misc'),
  path.join(WORKSPACE_DIR, '2026', 'react-doc', 'main', 'frontend', 'node_modules', '@wwf971', 'react-comp-misc'),
], path.join('mui', 'index.jsx'));

const reactDocLocate = () => locate('react-doc', 'the keys are read by the grammar of its keyboard maps', 'SCAP_REACT_DOC', [
  path.join(WORKSPACE_DIR, '2026', 'react-doc'),
], path.join('main', 'frontend', 'src', 'lib', 'doc-hotkey.js'));

module.exports = { APP_DIR, reactCompMiscLocate, reactDocLocate };
