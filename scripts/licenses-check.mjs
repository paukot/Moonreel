#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Refuses an npm package whose licence is not on the list of docs/19-stack.md
// (Dependencies and the supply chain). `cargo deny` does the same for crates.
//
//   node scripts/licenses-check.mjs     reads package-lock.json, no network, no dependencies
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

export const ALLOWED = [
  'MIT',
  'Apache-2.0',
  'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'Zlib',
  'Unicode-3.0',
  'MPL-2.0',
  'LGPL-2.1',
  'CC0-1.0',
  'Unlicense',
];

// The font licence is allowed for fonts only.
const FONT_PACKAGE = /^@fontsource(-variable)?\//;

/** One package, one licence, one reason. */
export const EXCEPTIONS = [
  {
    name: 'lru-cache',
    license: 'BlueOak-1.0.0',
    reason: 'Build and test only (below jsdom). Approved on 2026-12-26.',
  },
  {
    name: 'graceful-fs',
    license: 'BlueOak-1.0.0',
    reason: 'Build only (below Tailwind’s Vite plugin). Approved on 2026-12-26.',
  },
  {
    name: 'tslib',
    license: '0BSD',
    reason: 'Build only (bundled inside @tailwindcss/oxide-wasm32-wasi). Approved on 2026-12-26.',
  },
  {
    name: '@google/design.md',
    license: undefined,
    reason: 'Development only; the package states no licence. Approved on 2026-12-26.',
  },
  {
    name: 'format',
    license: undefined,
    reason: 'MIT, stated only in the old `licenses` field, which the lock file leaves out. Below @google/design.md.',
  },
];

/** Whether an SPDX expression such as `(MIT OR CC0-1.0) AND ISC` can be met by `allowed`. */
export function satisfies(expression, allowed) {
  const tokens = expression.match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;

  const either = () => {
    let ok = both();
    while (tokens[at] === 'OR') {
      at += 1;
      // Parse before combining, so the right side is consumed even when the left already passed.
      const next = both();
      ok = ok || next;
    }
    return ok;
  };

  const both = () => {
    let ok = one();
    while (tokens[at] === 'AND') {
      at += 1;
      const next = one();
      ok = ok && next;
    }
    return ok;
  };

  const one = () => {
    if (tokens[at] === '(') {
      at += 1;
      const ok = either();
      if (tokens[at] !== ')') return false;
      at += 1;
      return ok;
    }
    let id = tokens[at] ?? '';
    at += 1;
    if (tokens[at] === 'WITH') {
      id += ` WITH ${tokens[at + 1]}`;
      at += 2;
    }
    return allowed.includes(id);
  };

  const ok = either();
  return ok && at === tokens.length;
}

/** The packages of a `package-lock.json` that neither the list nor an exception covers. */
export function checkLock(lock, exceptions = EXCEPTIONS) {
  const problems = [];
  for (const [location, entry] of Object.entries(lock.packages)) {
    if (location === '' || entry.link) continue;
    const name = entry.name ?? location.split('node_modules/').pop();
    const { license } = entry;
    if (exceptions.some((e) => e.name === name && e.license === license)) continue;
    const allowed = FONT_PACKAGE.test(name) ? [...ALLOWED, 'OFL-1.1'] : ALLOWED;
    if (typeof license !== 'string') problems.push(`${name}@${entry.version}: states no licence`);
    else if (!satisfies(license, allowed)) problems.push(`${name}@${entry.version}: ${license} is not allowed`);
  }
  return [...new Set(problems)].sort();
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const lock = JSON.parse(fs.readFileSync(new URL('../package-lock.json', import.meta.url), 'utf8'));
  const problems = checkLock(lock);
  for (const problem of problems) console.error(`problem: ${problem}`);
  if (problems.length > 0) {
    console.error('A licence outside the list needs an answer in docs/13-legal-and-distribution.md first.');
    process.exit(1);
  }
  console.log(`OK: ${Object.keys(lock.packages).length - 1} npm packages have allowed licences.`);
}
