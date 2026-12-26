#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Writes the pseudo-locale src/locales/en-XA/: every English text with accents, 40 %
// longer and in brackets, to show text that is not translated or does not fit
// (docs/14-i18n-and-accessibility.md, Tooling). Git ignores it.
//
//   node scripts/i18n-pseudo.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const PLAIN = 'AEIOUYCNSZaeiouycnsz';
const ACCENTED = 'ÁÉÍÓÚÝÇŃŠŽáéíóúýçńšž';

// Placeholders and the numbered tags of <Trans> are code, and stay as they are.
const KEPT = /(\{\{[^}]*\}\}|<\/?\d+\/?>)/;

export function pseudoText(text) {
  const accented = text
    .split(KEPT)
    .map((part) => (KEPT.test(part) ? part : [...part].map((c) => ACCENTED[PLAIN.indexOf(c)] ?? c).join('')))
    .join('');
  return `[${accented} ${'~'.repeat(Math.ceil(text.length * 0.4))}]`;
}

/** A tree of messages with every text made pseudo. */
export function pseudo(node) {
  return typeof node === 'string'
    ? pseudoText(node)
    : Object.fromEntries(Object.entries(node).map(([key, value]) => [key, pseudo(value)]));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const from = fileURLToPath(new URL('../src/locales/en', import.meta.url));
  const to = fileURLToPath(new URL('../src/locales/en-XA', import.meta.url));
  fs.mkdirSync(to, { recursive: true });
  for (const name of fs.readdirSync(from)) {
    if (name === '_notes.json' || name === 'keyboard.json' || !name.endsWith('.json')) continue;
    const tree = JSON.parse(fs.readFileSync(path.join(from, name), 'utf8'));
    fs.writeFileSync(path.join(to, name), `${JSON.stringify(pseudo(tree), null, 2)}\n`);
  }
  console.log('Wrote src/locales/en-XA/');
}
