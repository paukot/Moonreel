// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { asText, collect, shippedCrates, shippedNpm } from './third-party.mjs';

let root;
beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'third-party-'));
});
afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

const standard = new Map([
  ['Apache-2.0', 'the Apache text\n'],
  ['MIT', 'the MIT text\n'],
]);

/** A package folder with these files. */
function component(name, licence, files = {}, authors = []) {
  const folder = path.join(root, name);
  for (const [file, content] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(folder, file)), { recursive: true });
    fs.writeFileSync(path.join(folder, file), content);
  }
  return { name, version: '1.0.0', licence, folder, authors };
}

describe('collect', () => {
  it('keeps every licence and notice file, and one copy of the same text', () => {
    const { packages, texts, problems } = collect(
      [
        component('b', 'MIT', { 'LICENSE-MIT': 'shared\r\n', 'README.md': 'no' }),
        component('a', 'Apache-2.0', { NOTICE: 'owed', LICENSE: 'shared\n', 'LICENSES/two': 'other' }),
      ],
      { standard },
    );

    expect(problems).toEqual([]);
    expect(packages.map((one) => [one.name, one.texts.map((at) => texts[at])])).toEqual([
      ['a', ['shared\n', 'other\n', 'owed\n']],
      ['b', ['shared\n']],
    ]);
    expect(texts).toHaveLength(3);
  });

  it.each([
    ['MIT OR Apache-2.0', 'Apache-2.0'],
    ['MIT/Apache-2.0', 'Apache-2.0'],
    ['MIT', 'MIT'],
  ])('gives the standard text for %s where a package ships none', (licence, chosen) => {
    const { packages, texts } = collect([component('a', licence, {}, ['Ada'])], { standard });

    expect(packages[0].texts.map((at) => texts[at])).toEqual([
      expect.stringMatching(new RegExp(`standard text of ${chosen} follows.*Ada[\\s\\S]*the .* text`)),
    ]);
  });

  it('gives every part of a licence that has two', () => {
    const { packages } = collect([component('a', 'MIT AND Apache-2.0')], { standard });

    expect(packages[0].texts).toHaveLength(2);
  });

  it.each([
    [undefined, 'a@1.0.0: states no licence'],
    ['SSPL-1.0', 'a@1.0.0: SSPL-1.0 is not allowed'],
    ['OFL-1.1', 'a@1.0.0: OFL-1.1 is not allowed'],
    ['Zlib', 'a@1.0.0: ships no licence file, and there is no standard text for Zlib'],
  ])('fails on %s', (licence, problem) => {
    const { packages, problems } = collect([component('a', licence)], { standard });

    expect(problems).toEqual([problem]);
    expect(packages).toEqual([]);
  });

  it('allows the font licence for a font', () => {
    const font = component('@fontsource-variable/one', 'OFL-1.1', { LICENSE: 'the font text' });

    expect(collect([font], { standard }).problems).toEqual([]);
  });

  it('writes each text under the components that are under it', () => {
    const list = collect([component('a', 'MIT', { LICENSE: 'one' }), component('b', 'MIT', { LICENSE: 'two' })], {
      standard,
    });

    const written = asText(list);

    expect(written).toMatch(/=\nb 1\.0\.0 \(MIT\)\n=+\n\ntwo/);
  });
});

it('walks the crates that are built into the program, and no others', () => {
  const crate = (name, source = 'registry') => ({
    id: name,
    name,
    version: '1.0.0',
    license: 'MIT',
    source,
    manifest_path: `/crates/${name}/Cargo.toml`,
    authors: [],
  });
  const needs = (pkg, kind = null) => ({ pkg, dep_kinds: [{ kind }] });
  const node = (id, deps = []) => ({ id, deps });
  const metadata = {
    packages: [crate('moonreel-desktop', null), crate('own', null), crate('used'), crate('built'), crate('tested')],
    resolve: {
      nodes: [
        node('moonreel-desktop', [needs('own'), needs('built', 'build'), needs('tested', 'dev')]),
        node('own', [needs('used')]),
        node('used'),
        node('built'),
        node('tested'),
      ],
    },
  };

  expect(shippedCrates(metadata).map((one) => [one.name, one.folder])).toEqual([['used', '/crates/used']]);
});

it('takes the npm packages that are shipped', () => {
  const lock = {
    packages: {
      '': {},
      'node_modules/react': { version: '1.0.0', license: 'MIT' },
      'node_modules/vite': { version: '1.0.0', license: 'MIT', dev: true },
      'node_modules/tailwindcss': { version: '1.0.0', license: 'MIT', dev: true },
    },
  };

  expect(shippedNpm(lock, root).map((one) => one.name)).toEqual(['react', 'tailwindcss']);
});
