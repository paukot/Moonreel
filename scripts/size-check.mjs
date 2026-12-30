#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Refuses a build whose files grew past their limits (docs/19-stack.md, Checks). Sizes are
// uncompressed: the app reads them from its own binary, not over a network.
//
//   npm run build && node scripts/size-check.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const KB = 1000;
const LIMITS = { entry: 450 * KB, chunk: 250 * KB, css: 100 * KB };

const kB = (bytes) => `${(bytes / KB).toFixed(1)} kB`;

/** The files a page asks for at the start: its own script, and the ones named beside it. */
export function startFiles(html) {
  const named = [...html.matchAll(/<(script|link)\b[^>]*?\b(?:src|href)="\/(assets\/[^"]+\.js)"/g)];
  const entry = named.find(([, tag]) => tag === 'script')?.[2];
  if (entry === undefined) throw new Error('index.html names no script of its own');
  return { entry, all: [...new Set(named.map(([, , file]) => file))] };
}

/** The files over their limit, biggest first. `sizes` maps a file to its bytes. */
export function tooLarge(sizes, entry) {
  const limit = (file) => (file === entry ? LIMITS.entry : file.endsWith('.css') ? LIMITS.css : LIMITS.chunk);
  return Object.entries(sizes)
    .filter(([file, size]) => /\.(js|css)$/.test(file) && size > limit(file))
    .sort(([, a], [, b]) => b - a)
    .map(([file, size]) => `${file} has ${kB(size)}, and ${kB(limit(file))} is the limit`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'dist');
  if (!fs.existsSync(path.join(dist, 'index.html'))) {
    console.error('problem: there is no build to look at. Run `npm run build` first.');
    process.exit(1);
  }
  const start = startFiles(fs.readFileSync(path.join(dist, 'index.html'), 'utf8'));
  const sizes = Object.fromEntries(
    fs.readdirSync(path.join(dist, 'assets')).map((name) => {
      const file = `assets/${name}`;
      return [file, fs.statSync(path.join(dist, file)).size];
    }),
  );
  const problems = tooLarge(sizes, start.entry);
  for (const problem of problems) console.error(`problem: ${problem}`);
  if (problems.length > 0) process.exit(1);
  const total = start.all.reduce((sum, file) => sum + sizes[file], 0);
  console.log(`OK: the entry script has ${kB(sizes[start.entry])}; the start loads ${kB(total)} of script in all.`);
}
