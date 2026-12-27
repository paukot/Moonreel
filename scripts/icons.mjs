#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Makes the app icons in src-tauri/icons/ from the drawings in src-tauri/icons/source/.
// Needs rsvg-convert, which renders the small size from the plain drawing: `tauri icon` takes
// one drawing for every size.
//
//   node scripts/icons.mjs
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const icons = path.join(root, 'src-tauri', 'icons');
const source = (name) => path.join(icons, 'source', name);
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-icons-'));
execFileSync('npx', ['tauri', 'icon', source('app.svg'), '--output', scratch], { cwd: root, stdio: 'ignore' });
for (const file of ['128x128.png', '128x128@2x.png', 'icon.png']) {
  fs.copyFileSync(path.join(scratch, file), path.join(icons, file));
}
fs.writeFileSync(
  path.join(icons, '32x32.png'),
  execFileSync('rsvg-convert', ['-w', '32', '-h', '32', source('small.svg')]),
);
fs.rmSync(scratch, { recursive: true });
