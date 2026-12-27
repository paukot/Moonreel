// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// The PKGBUILDs state by hand what other files own.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const json = (file) => JSON.parse(read(file));

const source = read('packaging/aur/moonreel/PKGBUILD');
const binary = read('packaging/aur/moonreel-bin/PKGBUILD');
const line = (text, start) => text.split('\n').find((one) => one.startsWith(start));

describe('the AUR packages', () => {
  it('are of the version of the app', () => {
    const { version } = json('package.json');

    expect(line(source, 'pkgver=')).toBe(`pkgver=${version}`);
    expect(line(binary, 'pkgver=')).toBe(`pkgver=${version}`);
  });

  it('fetch the upstream script that the build of this version pins', () => {
    const pin = json('engine/manifest/bundled.json');

    expect(line(source, '_commit=')).toBe(`_commit=${pin.ani_cli_commit}`);
    expect(source).toContain(`'${pin.ani_cli.sha256}'`);
  });

  it('need the same programs to run', () => {
    expect(line(binary, 'depends=')).toBe(line(source, 'depends='));
  });

  it('describe the app as its other packages do', () => {
    const { productName, bundle } = json('src-tauri/tauri.conf.json');
    const entry = read('packaging/aur/moonreel.desktop');

    expect(entry).toContain(`\nName=${productName}\n`);
    expect(entry).toContain(`\nComment=${bundle.shortDescription}\n`);
  });
});
