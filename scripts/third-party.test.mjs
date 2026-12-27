// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { asText, collect, ofTheBundler, shippedCrates, shippedNpm, standardLibrary } from './third-party.mjs';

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

it('takes the crates that cargo tree names, whatever the metadata reaches', () => {
  const crate = (name, version = '1.0.0', source = 'registry') => ({
    name,
    version,
    license: 'MIT',
    source,
    manifest_path: `/crates/${name}-${version}/Cargo.toml`,
    authors: [],
  });
  const metadata = {
    packages: [
      crate('moonreel-desktop', '0.1.0', null),
      crate('used'),
      crate('used', '2.0.0'),
      crate('derive'),
      // Switched on by a feature that only the tests ask for.
      crate('minisign'),
    ],
  };
  const tree = [
    'moonreel-desktop v0.1.0 (/home/someone/moonreel/src-tauri)',
    'used v2.0.0',
    'derive v1.0.0 (proc-macro)',
    'used v2.0.0 (*)',
    '',
  ].join('\n');

  expect(shippedCrates(metadata, tree).map((one) => [one.name, one.folder])).toEqual([
    ['used', '/crates/used-2.0.0'],
    ['derive', '/crates/derive-1.0.0'],
  ]);
});

it('takes the npm packages that are shipped', () => {
  const entry = (more = {}) => ({ version: '1.0.0', license: 'MIT', ...more });
  const lock = {
    packages: {
      '': {},
      'node_modules/react': entry(),
      'node_modules/native': entry({ optional: true }),
      'node_modules/vite': entry({ dev: true }),
      'node_modules/tailwindcss': entry({ dev: true }),
      // A shipped package would accept it, and it is there for development only.
      'node_modules/typescript': entry({ devOptional: true, optionalDependencies: { 'typescript-linux': '1.0.0' } }),
      'node_modules/typescript-linux': entry({ optional: true }),
    },
  };

  expect(shippedNpm(lock, root).map((one) => one.name)).toEqual(['react', 'native', 'tailwindcss']);
});

describe('standardLibrary', () => {
  const notice = `<h1>Copyright notices</h1>
<p>Copyright: The Rust Project Developers</p>
<h2 id="out-of-tree-dependencies">Out-of-tree dependencies</h2>
<h3>📦 one-1.0.0</h3>
<p><b>Authors:</b> Ada &#60;ada@example.org&#62;</p>
<pre>
Copyright (c) Ada
</pre>
<h3>📦 two-2.0.0</h3>
<pre>
   Copyright (c) Ada
</pre>
`;
  const toolchain = (files) => {
    for (const [file, content] of Object.entries(files)) {
      const at = path.join(root, 'share/doc/rust', file);
      fs.mkdirSync(path.dirname(at), { recursive: true });
      fs.writeFileSync(at, content);
    }
  };
  const licences = Object.fromEntries(
    ['Apache-2.0', 'MIT', 'BSD-2-Clause', 'Unicode-3.0', 'LLVM-exception'].map((id) => [`licenses/${id}.txt`, id]),
  );

  it('gives the notice, that of each crate it is made of once, and the licences', () => {
    toolchain({ 'COPYRIGHT-library.html': notice, ...licences });

    const { name, version, texts } = standardLibrary(root, '1.2.3');

    expect([name, version]).toEqual(['Rust standard library', '1.2.3']);
    expect(texts[0]).toContain('The Rust Project Developers');
    expect(texts[0]).toContain('one-1.0.0: Ada <ada@example.org>\ntwo-2.0.0');
    expect(texts.slice(1).map((text) => text.trim())).toEqual([
      'Copyright (c) Ada',
      'Apache-2.0',
      'MIT',
      'BSD-2-Clause',
      'Unicode-3.0',
      'LLVM-exception',
    ]);
  });

  it('reads them where the Rust package of Arch keeps them', () => {
    const at = (file, content) => {
      fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      fs.writeFileSync(path.join(root, file), content);
    };
    at('share/licenses/rust/COPYRIGHT-library.html.rustc', notice);
    for (const [file, content] of Object.entries(licences)) at(`share/doc/rustc/${file}`, content);

    const { texts } = standardLibrary(root, '1.2.3');

    expect(texts[0]).toContain('one-1.0.0: Ada <ada@example.org>');
    expect(texts.at(-1)).toBe('LLVM-exception');
  });

  it('fails where the toolchain has no notice', () => {
    toolchain(licences);

    expect(() => standardLibrary(root, '1.2.3')).toThrow(/COPYRIGHT-library/);
  });
});

it('lists the GStreamer plugin of the bundler for Linux alone', () => {
  fs.mkdirSync(path.join(root, 'packaging'));
  fs.writeFileSync(path.join(root, 'packaging/gst-plugin-tauri.txt'), 'the notices');

  expect(ofTheBundler(root, 'x86_64-unknown-linux-gnu')).toMatchObject([
    { name: 'gst-plugin-tauri', texts: ['the notices'] },
  ]);
  expect(ofTheBundler(root, 'x86_64-pc-windows-msvc')).toEqual([]);
});
