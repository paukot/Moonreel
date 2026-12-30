// SPDX-License-Identifier: GPL-3.0-or-later
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import { parseChangelog } from './scripts/changelog.mjs';

/** `virtual:changelog` is the changelog as entries. A file it cannot read stops the build. */
function changelog(): Plugin {
  const file = new URL('./CHANGELOG.md', import.meta.url);
  const id = '\0virtual:changelog';
  return {
    name: 'moonreel:changelog',
    resolveId: (source) => (source === 'virtual:changelog' ? id : undefined),
    load(loaded) {
      if (loaded !== id) return undefined;
      this.addWatchFile(file.pathname);
      return `export default ${JSON.stringify(parseChangelog(readFileSync(file, 'utf8')))};`;
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), changelog()],
  // An inlined file is a data: address, which the content security policy refuses for fonts.
  build: {
    assetsInlineLimit: 0,
    // WebKitGTK 2.40, the oldest that the packages run on, calls itself Safari 16.4.
    target: 'safari16.4',
    rolldownOptions: {
      output: {
        codeSplitting: {
          // What loads at the start and seldom changes, apart from the interface's own code.
          groups: [
            { name: 'react', test: /node_modules\/(react|react-dom|scheduler)\//, priority: 1 },
            { name: 'router', test: /node_modules\/react-router\//, priority: 1 },
            {
              name: 'components-base',
              test: /node_modules\/(@floating-ui|@base-ui\/utils|@base-ui\/react\/(internals|utils))\//,
              tags: ['$initial'],
              priority: 2,
            },
            { name: 'components', test: /node_modules\/@base-ui\//, tags: ['$initial'], priority: 1 },
            { name: 'libraries', test: /node_modules\//, tags: ['$initial'] },
          ],
        },
      },
    },
  },
  clearScreen: false,
  server: {
    // Not Vite's usual port, so another Vite or Tauri app can run beside this one.
    port: 5183,
    strictPort: true,
    host: '127.0.0.1',
    watch: {
      ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/.claude/**', '**/.agents/**', '**/.spikes/**'],
    },
  },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    include: ['src/**/*.test.{ts,tsx}', 'scripts/**/*.test.mjs', 'engine/manifest/*.test.mjs'],
  },
});
