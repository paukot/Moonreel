#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Writes src/styles/theme.generated.css from the front matter of DESIGN.md
// (docs/18-design-workflow.md, The generated theme).
//
//   node scripts/design-export.mjs           writes the theme
//   node scripts/design-export.mjs --check   fails when the committed theme differs
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';

export const DESIGN_FILE = new URL('../DESIGN.md', import.meta.url);
export const THEME_FILE = new URL('../src/styles/theme.generated.css', import.meta.url);

export function readTokens(markdown) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---\r?\n/.exec(markdown);
  if (!match) throw new Error('DESIGN.md has no front matter');
  return parse(match[1]);
}

/** A px size as rem, so that the text-scale setting scales it. */
function rem(value) {
  const match = /^(\d+(?:\.\d+)?)px$/.exec(value);
  if (!match) throw new Error(`not a px size: ${value}`);
  return `${Number(match[1]) / 16}rem`;
}

function group(tokens, path) {
  const value = path.split('.').reduce((node, key) => node?.[key], tokens);
  if (value === undefined) throw new Error(`DESIGN.md has no ${path}`);
  return value;
}

const declarations = (pairs) => pairs.map(([name, value]) => `  --${name}: ${value};`).join('\n');
const block = (selector, ...lines) => `${selector} {\n${lines.join('\n')}\n}\n`;

const colors = (map) => Object.entries(map).map(([name, value]) => [`color-${name}`, value]);
const shadows = (map) => Object.entries(map).map(([name, value]) => [`shadow-${name}`, value]);
const durations = (map) => Object.entries(map).filter(([name]) => name.startsWith('duration-'));

function textSize(name, style) {
  return [
    [`text-${name}`, rem(style.fontSize)],
    [`text-${name}--line-height`, rem(style.lineHeight)],
  ];
}

export function themeCss(tokens) {
  const { light: lightColors, ...dark } = group(tokens, 'colors');
  if (!lightColors) throw new Error('DESIGN.md has no colors.light');
  const unpaired = Object.keys(lightColors).filter((name) => !(name in dark));
  if (unpaired.length > 0) throw new Error(`light colours without a dark one: ${unpaired.join(', ')}`);

  const { light: lightShadows, ...darkShadows } = group(tokens, 'shadows');
  const styles = group(tokens, 'typography');
  const controller = group(tokens, 'controller.typography');
  const names = Object.keys(styles);
  if (names.sort().join() !== Object.keys(controller).sort().join()) {
    throw new Error('controller.typography needs a size for every typography style and no other');
  }

  const text = Object.entries(styles).flatMap(([name, style]) => [
    ...textSize(name, style),
    [`text-${name}--font-weight`, style.fontWeight],
    ...(style.letterSpacing ? [[`text-${name}--letter-spacing`, style.letterSpacing]] : []),
  ]);
  const radii = Object.entries(group(tokens, 'rounded')).map(([name, value]) => [`radius-${name}`, value]);
  const easings = Object.entries(group(tokens, 'motion'))
    .filter(([name]) => name.startsWith('easing-'))
    .map(([name, value]) => [name.replace('easing-', 'ease-'), value]);

  // Tailwind has no theme key for OpenType features, so a style that asks for one gets a
  // utility of the same name, which Tailwind merges with the generated size.
  const features = Object.entries(styles)
    .filter(([, style]) => style.fontFeature)
    .map(([name, style]) => block(`@utility text-${name}`, `  font-feature-settings: '${style.fontFeature}';`));

  return [
    '/* Generated from DESIGN.md by scripts/design-export.mjs. Do not edit: npm run design:export. */',
    block(
      '@theme',
      "  /* Tailwind's own palette, sizes and curves are dropped: these are the only ones. */",
      declarations(['color', 'radius', 'text', 'shadow', 'ease'].map((name) => [`${name}-*`, 'initial'])),
      '',
      declarations(colors(dark)),
      '',
      declarations([['font-sans', group(tokens, 'fonts.sans')]]),
      '',
      declarations(text),
      '',
      declarations([...radii, ...easings, ...shadows(darkShadows)]),
    ),
    block(':root', '  color-scheme: dark;', declarations(durations(group(tokens, 'motion')))),
    block(
      "[data-theme='light']",
      '  color-scheme: light;',
      declarations([...colors(lightColors), ...shadows(lightShadows)]),
    ),
    block(
      "[data-input='controller']",
      declarations(Object.entries(controller).flatMap(([name, style]) => textSize(name, style))),
    ),
    block("[data-motion='reduced']", declarations(durations(group(tokens, 'motion.reduced')))),
    ...features,
  ].join('\n');
}

export const exportTheme = () => themeCss(readTokens(fs.readFileSync(DESIGN_FILE, 'utf8')));

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const css = exportTheme();
  if (process.argv.includes('--check')) {
    const committed = fs.existsSync(THEME_FILE) ? fs.readFileSync(THEME_FILE, 'utf8') : '';
    if (committed !== css) {
      console.error('src/styles/theme.generated.css does not match DESIGN.md. Run: npm run design:export');
      process.exit(1);
    }
    console.log('OK: the theme matches DESIGN.md.');
  } else {
    fs.writeFileSync(THEME_FILE, css);
    console.log('Wrote src/styles/theme.generated.css');
  }
}
