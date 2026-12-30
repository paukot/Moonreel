// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// The PKGBUILDs state by hand what other files own, and the build of the other packages deletes
// folders in the one it is given.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const json = (file) => JSON.parse(read(file));

const source = read('packaging/aur/moonreel/PKGBUILD');
const binary = read('packaging/aur/moonreel-bin/PKGBUILD');
const line = (text, start) => text.split('\n').find((one) => one.startsWith(start));

describe('the AUR packages', () => {
  it('are of the version of the app', () => {
    const version = /^\[workspace\.package\]\nversion = "(.*)"$/m.exec(read('Cargo.toml'))[1];

    expect(line(source, 'pkgver=')).toBe(`pkgver=${version}`);
    expect(line(binary, 'pkgver=')).toBe(`pkgver=${version}`);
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

// A sign-in to a tracker comes back from the browser as a link moonreel://auth/….
describe('links to moonreel://', () => {
  it('are asked for in the packages that Tauri makes', () => {
    expect(json('src-tauri/tauri.conf.json').plugins['deep-link'].desktop.schemes).toEqual(['moonreel']);
  });

  it.each(['packaging/aur/moonreel.desktop', 'install.sh'])('are asked for in the desktop entry of %s', (file) => {
    const entry = /\[Desktop Entry\]\n(?:.+\n)+/.exec(read(file))[0];

    expect(entry).toMatch(/^Exec=.+ %U$/m);
    expect(entry).toMatch(/^MimeType=x-scheme-handler\/moonreel;$/m);
  });
});

// It is read from a pipe by `bash`, and a part of it that fails ends it without a word.
describe('install.sh', () => {
  it('finds the newest release in a long list', () => {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-install-'));
    try {
      const release = (version) => ({ tag_name: version, draft: false, body: 'What changed. '.repeat(20_000) });
      fs.writeFileSync(path.join(folder, 'list'), JSON.stringify([release('v9.9.9'), release('v0.1.0')], null, 2));
      // Nothing is fetched: only the list of the releases is there.
      const curl = `#!/bin/sh\ncase "$*" in *api.github.com*) cat '${folder}/list' ;; *) exit 22 ;; esac\n`;
      fs.writeFileSync(path.join(folder, 'curl'), curl, { mode: 0o755 });

      const { stdout, status } = spawnSync('bash', ['-s', '--', '--format', 'tar.gz'], {
        input: read('install.sh'),
        env: { ...process.env, PATH: `${folder}:${process.env.PATH}` },
        encoding: 'utf8',
      });

      expect(stdout).toContain('Installing Moonreel v9.9.9 (tar.gz)...');
      expect(status).toBe(22);
    } finally {
      fs.rmSync(folder, { recursive: true, force: true });
    }
  });
});

// The script runs from a repository of its own, so that a refusal that fails costs nothing. That
// repository has the script alone, so a run that is not refused ends before anything is fetched.
describe('the work folder of build-linux.sh', () => {
  const env = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };
  let folder;
  let repo;

  const write = (file, text) => {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text);
  };
  const build = (work) => spawnSync('bash', ['packaging/build-linux.sh', work], { cwd: repo, env, encoding: 'utf8' });

  beforeEach(() => {
    folder = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-packaging-'));
    repo = path.join(folder, 'repo');
    write(path.join(repo, 'packaging/build-linux.sh'), read('packaging/build-linux.sh'));
    write(path.join(repo, 'src/kept'), 'kept');
    const git = (...args) => execFileSync('git', ['-C', repo, ...args], { env, stdio: 'ignore' });
    git('init');
    git('add', '.');
    git('-c', 'user.name=test', '-c', 'user.email=test@localhost', 'commit', '-m', 'test');
  });
  afterEach(() => fs.rmSync(folder, { recursive: true, force: true }));

  it.each(['.', 'packaging', 'new/folder', '../repo/.'])('is not %s in the repository', (work) => {
    const run = build(work);

    expect(run.status).toBe(1);
    expect(run.stderr).toContain('is in the repository');
    expect(fs.readFileSync(path.join(repo, 'src/kept'), 'utf8')).toBe('kept');
    expect(fs.existsSync(path.join(repo, 'new'))).toBe(false);
  });

  it('is not a folder that holds something else', () => {
    write(path.join(folder, 'mine/src/kept'), 'kept');

    const run = build('../mine');

    expect(run.status).toBe(1);
    expect(run.stderr).toContain('did not put there');
    expect(fs.readdirSync(path.join(folder, 'mine'))).toEqual(['src']);
  });

  // The clone in `src` of a work folder has the script too, and `src` is deleted.
  it.each(['src', 'out/clone'])('is not one that holds the repository, at %s', (inside) => {
    const work = path.join(folder, 'work');
    write(path.join(work, '.moonreel-build'), '');
    fs.mkdirSync(path.dirname(path.join(work, inside)), { recursive: true });
    fs.renameSync(repo, path.join(work, inside));
    repo = path.join(work, inside);

    const run = build(work);

    expect(run.status).toBe(1);
    expect(run.stderr).toContain('holds the repository');
    expect(fs.readFileSync(path.join(repo, 'src/kept'), 'utf8')).toBe('kept');
  });

  it('may be a new one, and then the same one again', () => {
    for (const _ of [1, 2]) {
      const run = build('../work');

      expect(run.stderr).not.toContain('build-linux:');
      expect(fs.existsSync(path.join(folder, 'work/src/src/kept'))).toBe(true);
    }
  });
});
