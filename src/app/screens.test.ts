// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { START_WORDS } from './i18n';
import { SCREENS } from './screens';

const sources = import.meta.glob<string>(['../**/*.{ts,tsx}', '!../**/*.test.*', '!../api/**', '!../test/**'], {
  query: '?raw',
  import: 'default',
  eager: true,
});
const words = Object.keys(import.meta.glob(['../locales/en/*.json', '!../locales/en/_notes.json'])).map((file) =>
  file.replace(/^.*\/|\.json$/g, ''),
);

/** The key in `sources` of what a file imports, if that is a file of the app's own. */
function resolve(from: string, to: string): string | undefined {
  const { pathname } = new URL(to, new URL(from, 'file:///src/app/'));
  const file = pathname.replace('/src/', '../').replace('../app/', './');
  return ['', '.ts', '.tsx'].map((end) => file + end).find((name) => name in sources);
}

/** Every file that is loaded with these, themselves among them. What is imported later is not. */
function loadedWith(files: string[], seen = new Set<string>()): Set<string> {
  for (const file of files) {
    if (seen.has(file)) continue;
    seen.add(file);
    const imports = [...sources[file].matchAll(/^(?:import|export)\s(?!type)[^;]*?from '(\.[^']+)';/gm)];
    loadedWith(
      imports.flatMap(([, to]) => resolve(file, to) ?? []),
      seen,
    );
  }
  return seen;
}

/** The translation files these name, in \`useTranslation\` or before a key. */
const wordsOf = (files: Iterable<string>) =>
  new Set(
    [...files].flatMap((file) => {
      const named = [...sources[file].matchAll(/useTranslation\(([^)]*)\)/g)].map(([, names]) => names).join();
      return words.filter((name) => named.includes(`'${name}'`) || new RegExp(`['\`]${name}:`).test(sources[file]));
    }),
  );

const start = loadedWith([resolve('./', './Root') as string, resolve('./', './Shell') as string]);

it('has the words of all it starts with', () => {
  expect(start.size).toBeGreaterThan(50);
  // Home is one of the screens, though its code is there from the start.
  const home = loadedWith([resolve('./', '../screens/home/HomeScreen') as string]);
  const others = [...start].filter((file) => !home.has(file));
  expect([...wordsOf(others)].filter((name) => !(START_WORDS as readonly string[]).includes(name))).toEqual([]);
});

it.each(SCREENS)('$path is drawn with all its words there', async ({ load, words: loaded }) => {
  const { name } = await load();
  const file = Object.keys(sources).find((one) => sources[one].includes(`export function ${name}(`)) as string;
  const there: readonly string[] = [...START_WORDS, ...loaded];

  expect([...wordsOf(loadedWith([file]))].filter((one) => !there.includes(one))).toEqual([]);
});
