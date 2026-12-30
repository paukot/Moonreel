// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// `cn()` must know every size, shadow and curve name of the generated theme, and a class in
// src/ must not be built on a name the theme does not have: Tailwind writes no CSS for one, and
// nothing says so.
import fs from 'node:fs';
import { expect, it } from 'vitest';
import { THEME_NAMES } from '../src/components/ui/cn.ts';

const theme = fs.readFileSync(new URL('../src/styles/theme.generated.css', import.meta.url), 'utf8');

/** The names of one namespace in the theme, without the `--line-height` kind of additions. */
const named = (namespace) => [
  ...new Set(
    [...theme.matchAll(new RegExp(`--${namespace}-([a-z0-9-]+?)(?:--[a-z-]+)?:`, 'g'))].map((match) => match[1]),
  ),
];

it.each(Object.entries(THEME_NAMES))('knows every --%s name of the theme', (namespace, names) => {
  expect(new Set(named(namespace))).toEqual(new Set(names));
});

const COLOURS = new Set(named('color'));
/** What stands for no colour of its own. */
const NO_COLOUR = ['transparent', 'current', 'inherit'];
/** A variable of the theme, as in `duration-(--duration-base)`. */
const variable = (namespace) => new RegExp(`^\\(--${namespace}-(${named(namespace).join('|')})\\)$`);

/**
 * The utilities whose value is a name of the theme, and what else each takes that is not one:
 * a width, a side, a keyword of CSS. A value in square brackets is no name, and is not looked at.
 */
const FAMILIES = [
  { utility: /^rounded(-([trblse]|[tb][lr]|[se][se]))?$/, names: named('radius') },
  { utility: /^shadow$/, names: [...named('shadow'), 'none'] },
  { utility: /^duration$/, names: [], other: variable('duration') },
  { utility: /^ease$/, names: named('ease') },
  { utility: /^text$/, names: named('text'), other: /^(start|end|center|wrap|nowrap|balance|pretty|ellipsis|clip)$/ },
  { utility: /^bg$/, names: ['none', 'no-repeat'], other: /^(linear|radial|conic)-/ },
  // `border-box` is no class: it is a value of CSS that code names.
  {
    utility: /^border(-[trblxyse])?$/,
    names: ['solid', 'dashed', 'dotted', 'none', 'box'],
    other: /^(\d+|[trblxyse])$/,
  },
  { utility: /^(ring|ring-offset)$/, names: ['inset'], other: /^\d+$/ },
  { utility: /^outline$/, names: ['none', 'hidden'], other: /^(\d+|offset-\d+)$/ },
  { utility: /^(from|via|to)$/, names: [], other: /^\d+%$/ },
  { utility: /^divide$/, names: ['x', 'y'], other: /^\d+$/ },
  { utility: /^(fill|stroke)$/, names: ['none'], other: /^\d+$/ },
  // The names of the layout classes are for `@md:`. As a width, `max-w-md` would be a whole window.
  {
    utility: /^((max|min)-)?w$/,
    names: ['px', 'auto', 'full', 'screen', 'min', 'max', 'fit', 'prose', 'dvw'],
    other: /^[\d(]/,
  },
];
const HAS_COLOUR = /^(text|bg|border(-[trblxyse])?|ring|ring-offset|outline|from|via|to|divide|fill|stroke|shadow)$/;

/** Whether Tailwind has something to write for this utility with this value. */
function isOfTheTheme(utility, value) {
  const family = FAMILIES.find((one) => one.utility.test(utility));
  if (!family) return true;
  if (family.names.includes(value) || family.other?.test(value)) return true;
  return HAS_COLOUR.test(utility) && (COLOURS.has(value) || NO_COLOUR.includes(value));
}

const UTILITY =
  'rounded(?:-(?:[trblse]|[tb][lr]|[se][se]))?|(?:(?:max|min)-)?w|shadow|duration|ease|text|bg|border(?:-[trblxyse])?|ring-offset|ring|outline|from|via|to|divide|fill|stroke';
// With its variants before it, and an opacity after it.
const CLASS = new RegExp(
  `(?<![\\w-])(?:[\\w\\[\\]&=*'>.()@/-]+:)*!?(${UTILITY})-([a-z0-9(][\\w.%()#,:-]*?)(?:/[\\w\\[\\].%()-]+)?(?![\\w\\]\\[()%-])`,
  'g',
);
/** A container query by name, such as `@md:` or `@max-md/card:`. */
const QUERY = /(?<![\w-])(?:[\w-]+:)*@(?:max-)?([a-z0-9]+)(?:\/[\w-]+)?:/g;
const LAYOUT_CLASSES = named('container');
/** What is written between quotes on one line: where a class can be. */
const TEXT = /'([^'\n]*)'|"([^"\n]*)"|`([^`\n]*)`/g;

/** The classes of a source text that the theme has nothing for. */
function strangers(source) {
  const found = [];
  for (const [, ...kinds] of source.matchAll(TEXT)) {
    const text = kinds.find((kind) => kind !== undefined);
    for (const [name, utility, value] of text.matchAll(CLASS)) {
      if (!isOfTheTheme(utility, value)) found.push(name);
    }
    for (const [name, layoutClass] of text.matchAll(QUERY)) {
      if (!LAYOUT_CLASSES.includes(layoutClass)) found.push(name);
    }
  }
  return found;
}

it.each([
  ['rounded-2xl', false],
  ['rounded-t-lg', true],
  ['shadow-lg', false],
  ['shadow-raised', true],
  ['duration-200', false],
  ['duration-base', false],
  ['duration-(--duration-base)', true],
  ['ease-in-out', false],
  ['bg-surface-raised/90', false],
  ['hover:bg-surface-3', true],
  ['text-ink-muted', false],
  ['rounded-[calc(var(--spacing)*6)]', true],
  ['border-line', false],
  ['border-b-2', true],
  ['from-video/95', true],
  ['light:border-border/70', true],
  ['max-w-md', false],
  ['max-w-11/12', true],
  ['w-(--card-width)', true],
])('tells whether the theme has %s: %s', (name, is) => {
  expect(strangers(`className="flex ${name} gap-2"`)).toEqual(is ? [] : [name]);
});

it.each([
  ['@2xl:flex', ['@2xl:']],
  ['@md:flex', []],
  ['@max-sm/page:hidden', []],
  ['@min-[42rem]:flex', []],
])('tells whether the theme has the container query of %s', (name, strange) => {
  expect(strangers(`className="${name}"`)).toEqual(strange);
});

/** What `look` finds in the sources of the interface. */
function foundIn(look) {
  const folder = new URL('../src/', import.meta.url);
  const files = fs
    .readdirSync(folder, { recursive: true })
    .filter((name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) && !/^api\/|\.generated\./.test(name));
  return files.flatMap((name) => look(fs.readFileSync(new URL(name, folder), 'utf8')).map((one) => `${name}: ${one}`));
}

it('has no class in src/ that is built on a name the theme does not have', () => {
  expect(foundIn(strangers)).toEqual([]);
});

/** Movement that a reduced motion could not shorten, or that moves whatever happens to change. */
const untimed = (source) =>
  [...source.matchAll(TEXT)]
    .map(([, ...kinds]) => kinds.find((kind) => kind !== undefined))
    .filter((text) => /(?<![\w-])transition-[a-z[]/.test(text))
    .filter((text) => text.includes('transition-all') || !text.includes('duration-(--duration-'));

it.each([
  ['transition-colors', true],
  ['transition-all duration-(--duration-fast)', true],
  ['transition-opacity duration-(--duration-fast)', false],
])('tells whether the transition is untimed: %s', (name, is) => {
  expect(untimed(`className="flex ${name}"`)).toHaveLength(is ? 1 : 0);
});

it('has no transition in src/ without a duration of the theme', () => {
  expect(foundIn(untimed)).toEqual([]);
});
