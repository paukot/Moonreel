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
  poster: { fontSize: 56px, lineHeight: 1.1, fontWeight: 700 }
fluid:
  poster: 24px
controller:
  typography:
    numeric: { fontSize: 16px, lineHeight: 24px }
    poster: { fontSize: 64px, lineHeight: 1.1 }
  fluid:
    poster: 32px
  layout:
    tall: clamp(280px, 44cqh, 720px)
breakpoints:
  xs: 640px
  sm: 1280px
layout:
  bar-height: 56px
  tall: clamp(280px, 56cqh, 720px)
  peek: 0.35
  classes:
    xs: { page-padding: 16px, cards: 3 }
    sm: { page-padding: 24px, cards: 5 }
z:
  bar: 30
rounded:
  md: 10px
motion:
  duration-fast: 120ms
  delay-preview: 400ms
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
    expect(block(css, "[data-input='controller']")).toContain('--tall: clamp(17.5rem, 44cqh, 45rem);');
    expect(block(css, ':root')).toContain('--duration-fast: 120ms;');
    expect(block(css, "[data-motion='reduced']")).toContain('--duration-fast: 0ms;');
  });

  it('grows a fluid style with the content, from the first breakpoint to the last', () => {
    // 24 px at 640 px and 56 px at 1280 px: 5 px for every 100, from -8 px at no width.
    expect(block(css, '@theme')).toContain('--text-poster: clamp(1.5rem, -0.5rem + 5cqw, 3.5rem);');
    expect(block(css, '@theme')).toContain('--text-poster--line-height: 1.1;');
    expect(block(css, "[data-input='controller']")).toContain('--text-poster: clamp(2rem, 0rem + 5cqw, 4rem);');
  });

  it('writes layout sizes in rem, and leaves the other units and the numbers alone', () => {
    const root = block(css, ':root');
    expect(root).toContain('--bar-height: 3.5rem;');
    expect(root).toContain('--tall: clamp(17.5rem, 56cqh, 45rem);');
    expect(root).toContain('--peek: 0.35;');
    expect(root).toContain('--z-bar: 30;');
    expect(root).toContain('--delay-preview: 400ms;');
  });

  it('refuses a layout class that is no breakpoint, and a fluid size of no style', () => {
    const layout = fixture();
    delete layout.layout.classes.sm;
    expect(() => themeCss(layout)).toThrow('layout.classes');
    const fluid = fixture();
    fluid.fluid.gone = '10px';
    expect(() => themeCss(fluid)).toThrow('gone');
  });

  it('gives Tailwind the layout classes as container queries, and none of its own', async () => {
    const compiler = await compile(`${css}\n@tailwind utilities;`);
    const built = compiler.build(['layout-classes', '@sm:hidden', '@7xl:hidden']);
    expect(built).toContain('--cards: 3;');
    expect(built).toMatch(/@container \(width >= 80rem\) \{\s+--page-padding: 1\.5rem;\s+--cards: 5;/);
    expect(built).toMatch(/@container \(width >= 80rem\) \{\s+\S+ \{\s+display: none;/);
    expect(built).not.toContain('7xl');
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
