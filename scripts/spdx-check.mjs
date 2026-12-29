#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Refuses a source file without its licence line (docs/19-stack.md, Checks). Looks at what Git
// tracks, but for generated files.
//
//   node scripts/spdx-check.mjs
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const LINE = 'SPDX-License-Identifier: GPL-3.0-or-later';
// The line stands at the top, below a shebang or a doctype at most.
const WITHIN = 5;
const SOURCE = /\.(rs|ts|tsx|js|mjs|sh|css|sql|html)$/;
/** Shell files that are named after the program they stand in for. */
const WITHOUT_ENDING = /^engine\/(bridges|shims)\/(.*\/)?[^./]+$/;
const GENERATED = /^src\/api\/bindings\/|\.generated\.(ts|css)$/;

export const isSource = (file) => (SOURCE.test(file) || WITHOUT_ENDING.test(file)) && !GENERATED.test(file);

export const unmarked = (files, read) =>
  files.filter(
    (file) =>
      isSource(file) &&
      !read(file)
        .split('\n', WITHIN)
        .some((line) => line.includes(LINE)),
  );

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
  const files = execFileSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8' })
    .split('\0')
    .filter((file) => file && fs.existsSync(path.join(root, file)));
  const missing = unmarked(files, (file) => fs.readFileSync(path.join(root, file), 'utf8'));
  for (const file of missing) console.error(`problem: ${file} has no licence line`);
  if (missing.length > 0) process.exit(1);
  console.log(`OK: ${files.filter(isSource).length} source files carry their licence line.`);
}
