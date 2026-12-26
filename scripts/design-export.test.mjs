// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import { compile } from 'tailwindcss';
import { describe, expect, it } from 'vitest';
import { exportTheme, readTokens, THEME_FILE, themeCss } from './design-export.mjs';

const fixture = () =>
  readTokens(`---
colors:
  canvas: "#000000"
  light:
    canvas: "#FFFFFF"
fonts:
  sans: '"Face", sans-serif'
typography:
  numeric: { fontSize: 14px, lineHeight: 20px, fontWeight: 600, fontFeature: tnum }
controller:
  typography:
    numeric: { fontSize: 16px, lineHeight: 24px }
rounded:
  md: 10px
motion:
  duration-fast: 120ms
  easing-exit: cubic-bezier(0.4, 0, 1, 1)
  reduced:
    duration-fast: 0ms
shadows:
  raised: 0 1px 2px black
  light:
    raised: 0 1px 2px grey
---
`);

/** The declarations of the block that starts with `selector`. */
const block = (css, selector) => css.slice(css.indexOf(`${selector} {`)).split('\n}')[0];

describe('themeCss', () => {
  const css = themeCss(fixture());

  it('writes dark values in the theme, with sizes in rem', () => {
    const theme = block(css, '@theme');
    expect(theme).toContain('--color-canvas: #000000;');
    expect(theme).toContain('--text-numeric: 0.875rem;');
    expect(theme).toContain('--text-numeric--line-height: 1.25rem;');
    expect(theme).toContain('--radius-md: 10px;');
    expect(theme).toContain('--ease-exit: cubic-bezier(0.4, 0, 1, 1);');
  });

  it('writes the light, controller and reduced-motion blocks', () => {
    expect(block(css, "[data-theme='light']")).toContain('--color-canvas: #FFFFFF;');
    expect(block(css, "[data-theme='light']")).toContain('--shadow-raised: 0 1px 2px grey;');
    expect(block(css, "[data-input='controller']")).toContain('--text-numeric: 1rem;');
    expect(block(css, ':root')).toContain('--duration-fast: 120ms;');
    expect(block(css, "[data-motion='reduced']")).toContain('--duration-fast: 0ms;');
  });

  it('refuses a light colour with no dark one, and a style with no controller size', () => {
    const colour = fixture();
    colour.colors.light.glow = '#FFFFFF';
    expect(() => themeCss(colour)).toThrow('glow');
    const size = fixture();
    delete size.controller.typography.numeric;
    expect(() => themeCss(size)).toThrow('controller.typography');
  });

  it('gives Tailwind a text style with tabular figures, and none of its default palette', async () => {
    const compiler = await compile(`${css}\n@tailwind utilities;`);
    const built = compiler.build(['text-numeric', 'bg-canvas', 'bg-red-500']);
    expect(built).toContain('font-size: var(--text-numeric)');
    expect(built).toContain("font-feature-settings: 'tnum'");
    expect(built).toContain('background-color: var(--color-canvas)');
    expect(built).not.toContain('red-500');
  });
});

it('has the committed theme up to date with DESIGN.md', () => {
  expect(fs.readFileSync(THEME_FILE, 'utf8')).toBe(exportTheme());
});
