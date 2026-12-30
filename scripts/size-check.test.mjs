// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { expect, it } from 'vitest';
import { startFiles, tooLarge } from './size-check.mjs';

it('reads what the page loads at the start', () => {
  const html = `
    <script type="module" crossorigin src="/assets/index-a1.js"></script>
    <link rel="modulepreload" crossorigin href="/assets/react-b2.js">
    <link rel="stylesheet" crossorigin href="/assets/index-c3.css">`;

  expect(startFiles(html)).toEqual({
    entry: 'assets/index-a1.js',
    all: ['assets/index-a1.js', 'assets/react-b2.js'],
  });
  expect(() => startFiles('<p>Nothing</p>')).toThrow('names no script');
});

it('names the files over their limits, the biggest first', () => {
  const sizes = {
    'assets/index-a1.js': 450_000,
    'assets/react-b2.js': 250_000,
    'assets/router-d4.js': 250_100,
    'assets/index-c3.css': 100_000,
    'assets/manrope.woff2': 900_000,
  };

  expect(tooLarge(sizes, 'assets/index-a1.js')).toEqual([
    'assets/router-d4.js has 250.1 kB, and 250.0 kB is the limit',
  ]);
  expect(tooLarge({ 'assets/a.js': 450_100, 'assets/b.css': 100_100 }, 'assets/a.js')).toEqual([
    'assets/a.js has 450.1 kB, and 450.0 kB is the limit',
    'assets/b.css has 100.1 kB, and 100.0 kB is the limit',
  ]);
});
