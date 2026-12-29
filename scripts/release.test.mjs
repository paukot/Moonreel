// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// A release that says too much or carries the wrong file must not come about. The keys are made
// by Tauri's own command in a temporary folder and are gone with it.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { changesOf, checkFeed, isNewer, plainNotes, versionNumbers } from './release-feed.mjs';
import { aurChecksums, check, feed, moveChannel, prepare, verify } from './release.mjs';

const REPOSITORY = 'https://github.com/paukot/Moonreel';
const IMAGE = 'Moonreel_0.2.0_amd64.AppImage';
const CHANGELOG = `# Changelog

## 0.2.0 (2027-03-01)

A small one.

### New

- Something new.
- Something else.

### Fixed

- Something broken.
`;

const tauri = path.join(path.dirname(fileURLToPath(import.meta.url)), '../node_modules/@tauri-apps/cli/tauri.js');
// Without what the caller may have set: a real key has no business here.
const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('TAURI_')));
const signer = (args, more = {}) =>
  execFileSync(process.execPath, [tauri, 'signer', ...args], { env: { ...env, ...more }, stdio: 'ignore' });

let home;
let root;
let out;
let keys;

const makeKey = (name) => {
  const file = path.join(home, name);
  signer(['generate', '--ci', '--write-keys', file, '--password', 'test']);
  return { secret: fs.readFileSync(file, 'utf8'), pubkey: fs.readFileSync(`${file}.pub`, 'utf8') };
};
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};
const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const change = (file, from, to) => write(path.join(root, file), read(file).replace(from, to));
const sign = (secret, version) =>
  signer(['sign', ...(version ? ['--app-version', version] : []), path.join(out, IMAGE)], {
    TAURI_SIGNING_PRIVATE_KEY: secret,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: 'test',
  });
const sha256 = (text) => createHash('sha256').update(text).digest('hex');
const sum = () => {
  const names = [
    IMAGE,
    'Moonreel_0.2.0_linux-x86_64.tar.gz',
    'Moonreel_0.2.0_amd64.deb',
    'Moonreel-0.2.0-1.x86_64.rpm',
  ];
  const lines = names.map((name) => `${sha256(fs.readFileSync(path.join(out, name)))}  ${name}\n`);
  write(path.join(out, 'SHA256SUMS'), lines.join(''));
};

beforeAll(() => {
  home = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-release-'));
  keys = { own: makeKey('own'), other: makeKey('other') };
  // A signed release, of which each test gets a copy.
  root = path.join(home, 'made');
  out = path.join(root, 'out');
  write(
    path.join(root, 'Cargo.toml'),
    `[workspace]\nversion = "9.9.9"\n\n[workspace.package]\nedition = "2024"\nversion = "0.2.0"\nrepository = "${REPOSITORY}"\n\n[x]\nversion = "8"\n`,
  );
  write(path.join(root, 'CHANGELOG.md'), CHANGELOG);
  write(
    path.join(root, 'src-tauri/tauri.conf.json'),
    JSON.stringify({ plugins: { updater: { pubkey: keys.own.pubkey } } }),
  );
  for (const name of ['moonreel', 'moonreel-bin']) {
    write(path.join(root, `packaging/aur/${name}/PKGBUILD`), `pkgname=${name}\npkgver=0.2.0\npkgrel=4\n`);
  }
  write(path.join(out, IMAGE), 'the image');
  write(path.join(out, 'Moonreel_0.2.0_linux-x86_64.tar.gz'), 'the tarball');
  write(path.join(out, 'Moonreel_0.2.0_amd64.deb'), 'the deb');
  write(path.join(out, 'Moonreel-0.2.0-1.x86_64.rpm'), 'the rpm');
  write(path.join(out, 'THIRD-PARTY-SOURCES.md'), 'sources');
  sum();
  sign(keys.own.secret, '0.2.0');
});
afterAll(() => fs.rmSync(home, { recursive: true, force: true }));

beforeEach(() => {
  root = fs.mkdtempSync(path.join(home, 'root-'));
  out = path.join(root, 'out');
  fs.cpSync(path.join(home, 'made'), root, { recursive: true });
});

describe('versions', () => {
  it.each([
    ['0.2.0', '0.1.9', true],
    ['0.10.0', '0.9.0', true],
    ['1.0.0', '0.99.99', true],
    ['1.2.3', '1.2.3', false],
    ['1.0.1', '1.1.0', false],
  ])('%s after %s: %s', (version, than, newer) => {
    expect(isNewer(version, than)).toBe(newer);
  });

  it.each(['1.0', 'v1.0.0', '1.0.0-beta.1', '01.0.0', '1.0.0\n', ''])('takes no %j', (version) => {
    expect(() => versionNumbers(version)).toThrow('is not a version');
  });
});

describe('the changes', () => {
  it('are the newest entry, also as plain text', () => {
    expect(plainNotes(changesOf(CHANGELOG, '0.2.0'))).toBe(
      'A small one.\n\nNew:\n- Something new.\n- Something else.\n\nFixed:\n- Something broken.',
    );
  });

  it.each([
    ['are of another version', CHANGELOG.replace('0.2.0', '0.1.9'), /not headed by/],
    ['have no version', CHANGELOG.replace('0.2.0 (2027-03-01)', '2027-03-01'), /not headed by/],
    ['are more than the app shows', CHANGELOG + '- One more.\n'.repeat(57), /61 paragraphs and points/],
    ['have a text longer than the app shows', `${CHANGELOG}- ${'x'.repeat(501)}\n`, /longer than the 500/],
  ])('are refused when they %s', (_, text, problem) => {
    expect(() => changesOf(text, '0.2.0')).toThrow(problem);
  });

  it('may be just as much as the app shows', () => {
    changesOf(`${CHANGELOG}${'- One more.\n'.repeat(55)}- ${'x'.repeat(500)}\n`, '0.2.0');
  });
});

describe('the check before a release', () => {
  const git = () => '';

  it('passes for one that is ready', () => {
    expect(check(root)).toBe('0.2.0');
    expect(check(root, 'v0.2.0', git)).toBe('0.2.0');
  });

  it('finds an invalid key, a file of another version and what is not on main, all at once', () => {
    change('src-tauri/tauri.conf.json', keys.own.pubkey, 'not-a-valid-key');
    change('packaging/aur/moonreel-bin/PKGBUILD', '0.2.0', '0.1.0');
    const notThere = () => {
      throw new Error('git');
    };

    expect(() => check(root, 'v0.2.1', notThere)).toThrow(
      [
        'packaging/aur/moonreel-bin/PKGBUILD is not of version 0.2.0',
        'the tag v0.2.1 is not v0.2.0, the version in Cargo.toml',
        'the commit is not on main',
      ].join('\n'),
    );
  });

  it('allows unsigned releases when plugins.updater.pubkey is empty', () => {
    change('src-tauri/tauri.conf.json', keys.own.pubkey, '');
    fs.rmSync(path.join(out, `${IMAGE}.sig`));

    expect(check(root, 'v0.2.0', git)).toBe('0.2.0');
    expect(verify(root, out)).toEqual({ version: '0.2.0', signature: null });
    feed(root, out, new Date('2027-03-01T12:00:00Z'));
    expect(fs.existsSync(path.join(out, 'latest.json'))).toBe(false);
  });

  it('asks Git whether the commit is on main', () => {
    const run = (...args) =>
      execFileSync('git', ['-C', root, '-c', 'user.name=test', '-c', 'user.email=test@localhost', ...args], {
        env: { ...env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
        stdio: 'ignore',
      });
    run('init');
    run('add', '.');
    run('commit', '-m', 'one');
    run('update-ref', 'refs/remotes/origin/main', 'HEAD');
    check(root, 'v0.2.0');

    run('commit', '--allow-empty', '-m', 'two');

    expect(() => check(root, 'v0.2.0')).toThrow('the commit is not on main');
  });
});

describe('preparing a version', () => {
  const tree = { branch: 'dev', status: '' };
  const git = (command) => tree[command];

  it('writes it into its files, and nothing else of them', () => {
    change('CHANGELOG.md', '0.2.0', '0.10.0');
    let locked = 0;

    expect(prepare(root, '0.10.0', { git, lock: () => (locked += 1) })).toBe(true);

    expect(read('Cargo.toml')).toBe(
      fs.readFileSync(path.join(home, 'made/Cargo.toml'), 'utf8').replace('"0.2.0"', '"0.10.0"'),
    );
    expect(read('packaging/aur/moonreel/PKGBUILD')).toBe('pkgname=moonreel\npkgver=0.10.0\npkgrel=1\n');
    expect(locked).toBe(1);
    check(root);
  });

  it('has nothing to write for the version that is there', () => {
    expect(prepare(root, '0.2.0', { git, lock: () => expect.unreachable() })).toBe(false);
  });

  it.each([
    ['an older version', '0.1.0', {}, 'older than'],
    ['another branch', '0.2.0', { branch: 'main' }, 'on `dev`'],
    ['changes that are not committed', '0.2.0', { status: ' M x' }, 'not committed'],
    ['no entry in the changelog', '0.3.0', {}, 'not headed by'],
  ])('refuses %s', (_, version, more, problem) => {
    const before = read('Cargo.toml');
    expect(() => prepare(root, version, { git: (command) => ({ ...tree, ...more })[command] })).toThrow(problem);
    expect(read('Cargo.toml')).toBe(before);
  });
});

describe('the files of a release', () => {
  it('make a list that names the signed AppImage', () => {
    feed(root, out, new Date('2027-03-01T12:00:00Z'));

    const list = JSON.parse(fs.readFileSync(path.join(out, 'latest.json'), 'utf8'));
    expect(list).toEqual({
      version: '0.2.0',
      notes: plainNotes(changesOf(CHANGELOG, '0.2.0')),
      changes: changesOf(CHANGELOG, '0.2.0'),
      pub_date: '2027-03-01T12:00:00.000Z',
      platforms: {
        'linux-x86_64': {
          signature: fs.readFileSync(path.join(out, `${IMAGE}.sig`), 'utf8').trim(),
          url: `${REPOSITORY}/releases/download/v0.2.0/${IMAGE}`,
        },
      },
    });
  });

  it.each([
    ['another key', () => sign(keys.other.secret, '0.2.0'), 'not signed with the updater key'],
    ['no version in the signature', () => sign(keys.own.secret), 'not for version 0.2.0'],
    ['another version in the signature', () => sign(keys.own.secret, '0.1.0'), 'not for version 0.2.0'],
    [
      'an AppImage that was changed after it',
      () => {
        write(path.join(out, IMAGE), 'another');
        sum();
      },
      'not signed with the updater key',
    ],
    [
      'a package that was changed after the build',
      () => write(path.join(out, 'Moonreel_0.2.0_amd64.deb'), 'x'),
      'not of these',
    ],
    ['a file too many', () => write(path.join(out, 'more'), 'x'), 'the files of the release are'],
    ['no signature', () => fs.rmSync(path.join(out, `${IMAGE}.sig`)), 'the files of the release are'],
  ])('are refused with %s', (_, spoil, problem) => {
    spoil();

    expect(() => verify(root, out)).toThrow(problem);
    expect(() => feed(root, out)).toThrow(problem);
    expect(fs.existsSync(path.join(out, 'latest.json'))).toBe(false);
  });
});

describe('the beta channel', () => {
  const file = () => path.join(out, 'latest.json');
  const options = (answers, asked = []) => ({
    api: 'https://api.test',
    token: 'made-up',
    get: async (address, request) => {
      asked.push({ address, ...request, body: request.body && JSON.parse(request.body) });
      return answers.shift();
    },
  });
  const at = (version) =>
    Response.json({ sha: 'before', content: Buffer.from(JSON.stringify({ version })).toString('base64') });
  beforeEach(() => feed(root, out));

  it.each([
    ['nothing', () => new Response('', { status: 404 }), undefined],
    ['an older version', () => at('0.1.9'), 'before'],
  ])('gets the list after %s', async (_, before, sha) => {
    const asked = [];

    await expect(moveChannel(root, file(), options([before(), new Response('{}')], asked))).resolves.toBe(
      'beta.json is now at 0.2.0',
    );

    const [reading, writing] = asked;
    expect(reading.address).toBe('https://api.test/repos/paukot/Moonreel/contents/beta.json?ref=release-channels');
    expect(writing).toMatchObject({ method: 'PUT', body: { branch: 'release-channels' } });
    expect(writing.body.sha).toBe(sha);
    expect(Buffer.from(writing.body.content, 'base64').toString()).toBe(fs.readFileSync(file(), 'utf8'));
  });

  it.each(['0.2.0', '0.3.0'])('keeps %s', async (version) => {
    const asked = [];

    await expect(moveChannel(root, file(), options([at(version)], asked))).resolves.toBe(
      `beta.json stays at ${version}`,
    );

    expect(asked).toHaveLength(1);
  });

  it('does not take a failure for an empty channel', async () => {
    await expect(moveChannel(root, file(), options([new Response('', { status: 500 })]))).rejects.toThrow('HTTP 500');
  });

  it('says so when GitHub does not take the list', async () => {
    await expect(moveChannel(root, file(), options([at('0.1.0'), new Response('', { status: 409 })]))).rejects.toThrow(
      'HTTP 409',
    );
  });

  it.each([
    [
      'another address',
      (list) => (list.platforms['linux-x86_64'].url = 'https://example.test/a.AppImage'),
      'is not a file of this release',
    ],
    [
      'an address that leads elsewhere',
      (list) => (list.platforms['linux-x86_64'].url += '/../../../x'),
      'is not a file of this release',
    ],
    ['another version of its file', (list) => (list.version = '0.2.1'), 'the list is of version 0.2.1'],
    ['no file', (list) => (list.platforms = {}), 'the list names no file'],
    [
      'the changes of another version',
      (list) => (list.changes.version = '0.1.0'),
      'the changes in the list are not those of 0.2.0',
    ],
  ])('takes no list with %s', async (_, spoil, why) => {
    const list = JSON.parse(fs.readFileSync(file(), 'utf8'));
    spoil(list);
    write(file(), JSON.stringify(list));

    const asked = [];

    await expect(moveChannel(root, file(), options([], asked))).rejects.toThrow(why);

    expect(asked).toEqual([]);
  });

  it('is only led to the version that was asked for', () => {
    const list = JSON.parse(fs.readFileSync(file(), 'utf8'));

    expect(() => checkFeed(list, { version: '0.3.0', repository: REPOSITORY })).toThrow('not 0.3.0');
  });
});

it('gives the checksums of the published files for the AUR', async () => {
  const asked = [];
  const get = async (address) => {
    asked.push(address);
    return new Response(address.endsWith('.deb') ? 'the deb' : 'the source');
  };

  await expect(aurChecksums(root, '0.2.0', get)).resolves.toEqual({
    source: sha256('the source'),
    deb: sha256('the deb'),
  });

  expect(asked).toEqual([
    `${REPOSITORY}/archive/refs/tags/v0.2.0.tar.gz`,
    `${REPOSITORY}/releases/download/v0.2.0/Moonreel_0.2.0_amd64.deb`,
  ]);
  await expect(aurChecksums(root, '0.2.0', async () => new Response('', { status: 404 }))).rejects.toThrow('HTTP 404');
});
