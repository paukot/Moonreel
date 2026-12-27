#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Recomputes every pair of the contrast tables of DESIGN.md with the WCAG formula, and
// fails when a stated ratio is wrong or below the level of its row.
//
//   node scripts/design-contrast.mjs
//
// A row reads "`fg` / `fg` on `bg` / `bg`", with "over `base`" for a see-through token and
// "any surface" for all of them. Only one side of a row may name several tokens, so that
// the ratios have an order.
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { DESIGN_FILE, readTokens } from './design-export.mjs';

const SURFACES = /^(canvas|surface-\d+|selected)$/;

const channels = (hex) => {
  const match = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(hex);
  if (!match) throw new Error(`not a colour: ${hex}`);
  const rgb = [0, 2, 4].map((i) => parseInt(match[1].slice(i, i + 2), 16));
  return { rgb, alpha: match[2] ? parseInt(match[2], 16) / 255 : 1 };
};

const luminance = (rgb) => {
  const [r, g, b] = rgb.map((c) => c / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

export function contrast(a, b) {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

/** What the eye sees when a see-through colour lies on an opaque one. */
const blend = (top, base) => top.rgb.map((c, i) => c * top.alpha + base[i] * (1 - top.alpha));

/** The backticked names of a list such as "`a` / `b`"; null when anything else is in it. */
function names(list) {
  const rest = list.replace(/`[a-z0-9-]+`/g, '').replace(/\s|\/|\band\b/g, '');
  const found = [...list.matchAll(/`([a-z0-9-]+)`/g)].map((match) => match[1]);
  return rest === '' && found.length > 0 ? found : null;
}

/** The least ratio each pair of a row has to reach, or null for a level that is not known. */
function minima(level, count) {
  if (level.startsWith('3:1')) return Array(count).fill(3);
  const match = /^(AAA|AA)(?: or better)?(?: \(AAA on the first (\w+)(?: two)?\))?$/.exec(level);
  if (!match) return null;
  const first = { two: 2, three: 3, four: 4, five: 5 }[match[2]] ?? 0;
  const base = match[1] === 'AAA' ? 7 : 4.5;
  return Array.from({ length: count }, (_, i) => (i < first ? 7 : base));
}

/** Problems of one row of a table, against the colours of its theme. */
function checkRow(pair, stated, level, colors) {
  const match = /^(.+?) on (any surface|.+?)(?: over (.+))?$/.exec(pair);
  const foregrounds = match && names(match[1]);
  const backgrounds =
    match && (match[2] === 'any surface' ? Object.keys(colors).filter((name) => SURFACES.test(name)) : names(match[2]));
  const bases = match?.[3] ? names(match[3]) : [null];
  if (!foregrounds || !backgrounds || !bases) return [`cannot read the pair: ${pair}`];
  const unknown = [...foregrounds, ...backgrounds, ...bases].filter((name) => name && !colors[name]);
  if (unknown.length > 0) return [`${pair}: no colour token ${unknown.join(', ')}`];

  // A list of bases goes with one background: the same tint over several surfaces.
  const unders = backgrounds.flatMap((bg) => bases.map((base) => ({ bg, base })));
  const combos = foregrounds.flatMap((fg) => unders.map((under) => ({ fg, ...under })));
  const measured = [];
  for (const { fg, bg, base } of combos) {
    const front = channels(colors[fg]);
    const back = channels(colors[bg]);
    const label = `${fg} on ${bg}${base ? ` over ${base}` : ''}`;
    if (front.alpha < 1) return [`${label}: the text colour is see-through`];
    if (back.alpha < 1 && !base) return [`${label}: ${bg} is see-through, so the row needs "over"`];
    const under = base ? channels(colors[base]) : null;
    // What lies under a see-through base is not known, so nothing can be measured on it.
    if (under && under.alpha < 1) return [`${label}: ${base} is see-through itself, so it cannot lie under`];
    measured.push({ label, ratio: contrast(front.rgb, under ? blend(back, under.rgb) : back.rgb) });
  }

  const below = /^under (\d+(?:\.\d+)?)$/.exec(stated);
  if (below) {
    if (!level.startsWith('Decorative')) return [`${pair}: "${stated}" is for decorative pairs only`];
    return measured
      .filter(({ ratio }) => ratio >= Number(below[1]))
      .map(({ label, ratio }) => `${label} is ${ratio.toFixed(1)}, the table says ${stated}`);
  }

  if (foregrounds.length > 1 && unders.length > 1) return [`${pair}: name several tokens on one side only`];
  const ratios = stated.split('/').map((value) => value.trim());
  if (ratios.length !== measured.length) return [`${pair}: ${measured.length} pairs, ${ratios.length} ratios`];
  const required = minima(level, measured.length);
  if (!required) return [`${pair}: unknown level "${level}"`];
  return measured.flatMap(({ label, ratio }, i) => {
    if (Number(ratios[i]) !== Number(ratio.toFixed(1))) {
      return [`${label} is ${ratio.toFixed(1)}, the table says ${ratios[i]}`];
    }
    // Against the unrounded ratio: 4.497 does not pass AA.
    return ratio < required[i] ? [`${label} is ${ratio.toFixed(2)}, below ${required[i]}`] : [];
  });
}

export function checkContrast(markdown) {
  const { light, ...dark } = readTokens(markdown).colors;
  const themes = { dark, light: { ...dark, ...light } };
  const problems = [];
  const rows = { dark: 0, light: 0 };
  const section = /### Measured contrast\r?\n([\s\S]*?)(?=\r?\n###? |$)/.exec(markdown)?.[1] ?? '';
  let theme = null;
  for (const line of section.split(/\r?\n/)) {
    if (!line.startsWith('|')) {
      theme = null;
      continue;
    }
    const cells = line
      .split('|')
      .slice(1, -1)
      .map((cell) => cell.trim());
    const header = /^Pair \((dark|light)\)$/.exec(cells[0]);
    if (header) theme = header[1];
    else if (theme && !/^-+$/.test(cells[0])) {
      rows[theme] += 1;
      problems.push(...checkRow(cells[0], cells[1], cells[2], themes[theme]).map((p) => `${theme}: ${p}`));
    }
  }
  for (const [name, count] of Object.entries(rows)) if (count === 0) problems.push(`no table for the ${name} theme`);
  return problems;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const problems = checkContrast(fs.readFileSync(DESIGN_FILE, 'utf8'));
  for (const problem of problems) console.error(`problem: ${problem}`);
  if (problems.length > 0) process.exit(1);
  console.log('OK: every contrast pair of DESIGN.md is as stated and reaches its level.');
}
