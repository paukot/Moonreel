// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// `cn()` must know every size, shadow and curve name of the generated theme.
import fs from 'node:fs';
import { expect, it } from 'vitest';
import { THEME_NAMES } from '../src/components/ui/cn.ts';

const theme = fs.readFileSync(new URL('../src/styles/theme.generated.css', import.meta.url), 'utf8');

/** The names of one namespace in the theme, without the `--line-height` kind of additions. */
const named = (namespace) => [
  ...new Set([...theme.matchAll(new RegExp(`--${namespace}-([a-z-]+?)(?:--[a-z-]+)?:`, 'g'))].map((match) => match[1])),
];

it.each(Object.entries(THEME_NAMES))('knows every --%s name of the theme', (namespace, names) => {
  expect(new Set(named(namespace))).toEqual(new Set(names));
});
