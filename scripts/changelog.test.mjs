// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import { expect, it } from 'vitest';
import { parseChangelog } from './changelog.mjs';

it('reads the file of the project', () => {
  const entries = parseChangelog(fs.readFileSync(new URL('../CHANGELOG.md', import.meta.url), 'utf8'));

  expect(entries.at(-1)).toMatchObject({ date: '2026-12-26', sections: [{ kind: 'new' }] });
  expect(entries.at(-1).intro[0]).toMatch(/^The first version/);
});

it('reads entries, their paragraphs and points that go on', () => {
  const text = [
    '# Changelog',
    '',
    'About this file.',
    '',
    '## 0.2.0 (2027-04-01)',
    '',
    '### Fixed',
    '',
    '- A long point',
    '  that goes on.',
    '- Ctrl+1 opens Home.',
    '',
    '## 2027-03-01',
    'A paragraph',
    'of two lines.',
    '',
    'Another.',
  ].join('\n');

  expect(parseChangelog(text)).toEqual([
    {
      version: '0.2.0',
      date: '2027-04-01',
      intro: [],
      sections: [{ kind: 'fixed', points: ['A long point that goes on.', 'Ctrl+1 opens Home.'] }],
    },
    { date: '2027-03-01', intro: ['A paragraph of two lines.', 'Another.'], sections: [] },
  ]);
});

const entry = (...lines) => ['# Changelog', '## 2027-03-01', ...lines].join('\n');

it.each([
  ['## 2027-03-01\ntext', 1],
  ['# Changelog\n## March', 2],
  ['# Changelog\n## 2027-02-30', 2],
  ['# Changelog\n## 2027-03-01\ntext\n## 2027-04-01', 4],
  ['# Changelog\n## 2027-03-01\n## 2027-02-01\ntext', 3],
  [entry('### Removed', '- a'), 3],
  [entry('### New', '### Fixed', '- a'), 4],
  [entry('### New'), 3],
  [entry('#### Deep'), 3],
  [entry('- a'), 3],
  [entry('### New', '1. a'), 4],
  [entry('### New', '- a', '  - nested [x](y)'), 5],
  [entry('### New', '- a', '    nested'), 5],
  [entry('### New', '- a', '', 'text'), 6],
  [entry('See https://example.com'), 3],
  [entry('A <b>word</b>'), 3],
  [entry('A *word*'), 3],
  [entry('A `word`'), 3],
  [entry('| a |'), 3],
])('refuses %j at line %i', (text, line) => {
  expect(() => parseChangelog(text)).toThrow(`line ${line}:`);
});
