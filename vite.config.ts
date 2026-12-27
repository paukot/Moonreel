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
  build: { assetsInlineLimit: 0 },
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
