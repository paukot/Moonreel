// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// The mock host is for `npm run dev:mock` and tests, the gallery for development. No build may
// carry either (docs/19-stack.md, docs/15-testing.md).
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { afterAll, beforeAll, expect, it } from 'vitest';

const root = fileURLToPath(new URL('..', import.meta.url));
// Text that only the fixtures hold.
const MARKER = '0.0.0-mock';
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-dist-'));

let built = '';
beforeAll(async () => {
  // The build as `npm run build` makes it: Vitest's own NODE_ENV would leave DEV on.
  await promisify(execFile)(
    process.execPath,
    [path.join(root, 'node_modules/vite/bin/vite.js'), 'build', '--outDir', out, '--emptyOutDir'],
    { cwd: root, env: { ...process.env, NODE_ENV: 'production' } },
  );
  built = fs
    .readdirSync(out, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => fs.readFileSync(path.join(entry.parentPath, entry.name), 'utf8'))
    .join('\n');
});
afterAll(() => fs.rmSync(out, { recursive: true, force: true }));

it('leaves the fixtures out of a build', () => {
  // Both must hold, or the search below would pass whatever the build did.
  expect(fs.readFileSync(path.join(root, 'src/api/mocks/index.ts'), 'utf8')).toContain(MARKER);
  expect(built).toContain('Moonreel');

  expect(built).not.toContain(MARKER);
});

it('leaves the gallery out of a build', () => {
  const marker = 'The Lighthouse at Low Tide';
  expect(fs.readFileSync(path.join(root, 'src/screens/gallery/data.ts'), 'utf8')).toContain(marker);

  expect(built).not.toContain(marker);
  expect(built).not.toContain('dev/gallery');
});
