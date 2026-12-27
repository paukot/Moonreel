#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Makes the app icons in src-tauri/icons/ from the drawings in src-tauri/icons/source/.
// Needs rsvg-convert, which renders the small sizes from the plain drawing: `tauri icon`
// takes one drawing for every size.
//
//   node scripts/icons.mjs
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** An .ico of PNG images, each of which is square and at most 256 px. */
export function ico(images) {
  const header = Buffer.alloc(6 + 16 * images.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach(({ size, png }, index) => {
    const at = 6 + 16 * index;
    // A byte holds no 256, which is written as 0.
    header.writeUInt8(size % 256, at);
    header.writeUInt8(size % 256, at + 1);
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(png.length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  return Buffer.concat([header, ...images.map(({ png }) => png)]);
}

function main() {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const icons = path.join(root, 'src-tauri', 'icons');
  const source = (name) => path.join(icons, 'source', name);
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-icons-'));
  const tauri = (drawing, folder, files) => {
    const out = path.join(scratch, folder);
    execFileSync('npx', ['tauri', 'icon', drawing, '--output', out], { cwd: root, stdio: 'ignore' });
    for (const file of files) fs.copyFileSync(path.join(out, file), path.join(icons, file));
  };
  const render = (drawing, size) => execFileSync('rsvg-convert', ['-w', `${size}`, '-h', `${size}`, drawing]);

  tauri(source('app.svg'), 'app', ['128x128.png', '128x128@2x.png', 'icon.png']);
  tauri(source('mac.svg'), 'mac', ['icon.icns']);
  fs.writeFileSync(path.join(icons, '32x32.png'), render(source('small.svg'), 32));
  const sized = (name, sizes) => sizes.map((size) => ({ size, png: render(source(name), size) }));
  fs.writeFileSync(
    path.join(icons, 'icon.ico'),
    ico([...sized('small.svg', [32, 16, 24]), ...sized('app.svg', [48, 64, 256])]),
  );
  fs.rmSync(scratch, { recursive: true });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
