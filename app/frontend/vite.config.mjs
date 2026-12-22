import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

// The pages of the windows (doc/scap_impl_ui.md): the editor (index.html), the frozen screen a rectangle
// is chosen on (overlay.html), the countdown of a screenshot (countdown.html), the bar and the frame of a recording (record.html). Relative paths, so
// the built pages are served by the windows themselves. Drawn with react-comp-misc's Material UI kit
// (given this app's words and store by src/kit-host.js), with this app's own copy of each library the
// kit draws with; the keys are read by react-doc's own grammar module (@react-doc/hotkey).
const requireHere = createRequire(import.meta.url);
const { reactCompMiscLocate, reactDocLocate } = requireHere('../script-build/locate.js');

const here = fileURLToPath(new URL('.', import.meta.url));
const appDir = path.join(here, '..');
const reactCompMisc = reactCompMiscLocate();
const reactDoc = reactDocLocate();
const { kitAliasList, kitDedupeList } = requireHere(path.join(reactCompMisc, 'mui', 'vite.cjs'));

export default defineConfig({
  root: here,
  base: './',
  plugins: [react()],
  resolve: {
    alias: [
      ...kitAliasList(reactCompMisc),
      { find: /^@react-doc\/hotkey$/, replacement: path.join(reactDoc, 'main', 'frontend', 'src', 'lib', 'doc-hotkey.js') },
    ],
    dedupe: [...kitDedupeList(reactCompMisc), 'react', 'react-dom', '@emotion/react', '@emotion/styled', '@mui/material', '@mui/icons-material', '@mui/system', 'mobx', 'mobx-react-lite'],
  },
  // the windows open this address while the pages are developed (src-tauri/tauri.conf.json: devUrl)
  server: { port: 45431, strictPort: true, host: 'localhost', fs: { allow: [appDir, reactCompMisc, reactDoc] } },
  clearScreen: false,
  build: {
    outDir: 'dist', emptyOutDir: true, chunkSizeWarningLimit: 2000, target: ['es2021', 'chrome105', 'safari15'],
    rollupOptions: { input: { index: path.join(here, 'index.html'), overlay: path.join(here, 'overlay.html'), countdown: path.join(here, 'countdown.html'), record: path.join(here, 'record.html') } },
  },
});
