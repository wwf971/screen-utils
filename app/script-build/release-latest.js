// Publishes the one release of Screen Capture (doc/scap_impl_build.md#releasing): while the project is
// young there are no version numbers, only `latest`, replaced by each release. The Windows build is
// made (unless --no-build), zipped as ScreenCapture-windows-x64.zip (app\ScreenCapture.exe: the data
// folder is made beside app\ when it runs), the release and the tag `latest` before it taken away, the
// tag put on the commit checked out (which must be on GitHub already), and the release made again with
// the zip. Windows only: on macOS the app draws a stand-in screen, so no mac build is released.
//
//   node script-build/release-latest.js [--no-build]
//
// Needs gh (logged in to the account owning the repository) and zip.
const { execFileSync, spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const APP_DIR = path.join(__dirname, '..');
const REPO_DIR = path.join(APP_DIR, '..');
const TAG = 'latest';
const ASSET = 'ScreenCapture-windows-x64';

const run = (command, argList) => {
  console.log(`  = ${command} ${argList.join(' ')}`);
  return execFileSync(command, argList, { cwd: REPO_DIR, stdio: 'inherit', encoding: 'utf8' });
};
const read = (command, argList) => execFileSync(command, argList, { cwd: REPO_DIR, encoding: 'utf8' }).trim();

// the time it was made, with its zone: 2026-12-14 01:20 +09
function timeText(date) {
  const offset = -date.getTimezoneOffset();
  const local = new Date(date.getTime() + offset * 60000).toISOString();
  const abs = Math.abs(offset);
  return `${local.slice(0, 10)} ${local.slice(11, 16)} ${offset >= 0 ? '+' : '-'}${String(Math.floor(abs / 60)).padStart(2, '0')}${abs % 60 ? String(abs % 60).padStart(2, '0') : ''}`;
}

function main() {
  const repo = read('gh', ['repo', 'view', '--json', 'nameWithOwner', '--jq', '.nameWithOwner']);
  const commit = read('git', ['rev-parse', 'HEAD']);
  const subject = read('git', ['log', '-1', '--format=%s']);
  // the tag names a commit GitHub has
  const branch = read('git', ['rev-parse', '--abbrev-ref', 'HEAD']);
  const remote = spawnSync('git', ['branch', '-r', '--contains', commit], { cwd: REPO_DIR, encoding: 'utf8' }).stdout.trim();
  if (!remote) throw new Error(`${commit.slice(0, 7)} (${branch}) is not on GitHub yet: push it first`);
  const dirty = read('git', ['status', '--porcelain']);
  if (dirty) console.log(`note: what is not committed is in the build, not in the commit the tag names:\n${dirty}`);

  if (!process.argv.includes('--no-build')) run('node', [path.join('app', 'script-build', 'run-build.js'), 'win']);
  const from = path.join(APP_DIR, 'build', 'win', 'ScreenCapture.exe');
  if (!fs.existsSync(from)) throw new Error(`${from} is not built: node script-build/run-build.js win`);
  const stageDir = path.join(APP_DIR, 'build', 'release');
  fs.rmSync(stageDir, { recursive: true, force: true });
  fs.mkdirSync(path.join(stageDir, ASSET, 'app'), { recursive: true });
  fs.copyFileSync(from, path.join(stageDir, ASSET, 'app', 'ScreenCapture.exe'));
  execFileSync('zip', ['-qr', `${ASSET}.zip`, ASSET], { cwd: stageDir, stdio: 'inherit' });
  const zip = path.join(stageDir, `${ASSET}.zip`);

  const notes = `The one release of Screen Capture: a screenshot and screen-recording tool for Windows. There are no version numbers yet: this release is replaced by the next one.

Built from ${commit.slice(0, 7)} (${subject}), ${timeText(new Date())}.

**Download** \`${ASSET}.zip\`, unzip it anywhere and run \`app\\ScreenCapture.exe\`. It keeps its data in the folder \`data\` beside \`app\` (the folder can be moved in Settings). Windows 10 or 11 (x64) with the WebView2 runtime (part of Windows 11). macOS is not supported yet.

- \`Alt+Q\` captures a rectangle, \`Alt+Shift+Q\` the whole screen, \`Alt+Shift+W\` the window in front, \`Alt+Shift+R\` records a rectangle (mp4 or gif). Every key can be changed, in the editor or system-wide.
- Captures open as tabs of an editor: crop, resize, draw shapes, arrows, pen strokes and text, copy and save. A closed tab is reopened by \`Ctrl+Shift+T\`, and the tabs are still there after a restart.
- Shapes stay editable: resized by their handles, selected several at a time, copied between images; the drawing can be kept in the PNG saved, to be edited again later.
- Recordings are trimmed on a timeline, without encoding the video again by default.
- Files are named from the time of the capture by a pattern you write (\`20261212_02252200+09.png\`).
- A capture released without a saved file waits in the trashbin for 30 days.
- English, 简体中文, 日本語.
`;
  const notesFile = path.join(stageDir, 'notes.md');
  fs.writeFileSync(notesFile, notes);

  // the release before, and its tag, taken away; the tag put on this commit
  spawnSync('gh', ['release', 'delete', TAG, '--repo', repo, '--yes', '--cleanup-tag'], { cwd: REPO_DIR, stdio: 'inherit' });
  run('git', ['tag', '-f', TAG, commit]);
  run('git', ['push', '-f', 'origin', `refs/tags/${TAG}`]);
  run('gh', ['release', 'create', TAG, zip, '--repo', repo, '--title', 'Screen Capture (latest)', '--notes-file', notesFile, '--verify-tag', '--latest']);
  console.log(`released: https://github.com/${repo}/releases/tag/${TAG}`);
  console.log(`download: https://github.com/${repo}/releases/download/${TAG}/${ASSET}.zip`);
}

try {
  main();
} catch (error) {
  console.error(`the release failed: ${error.message}`);
  process.exit(1);
}
