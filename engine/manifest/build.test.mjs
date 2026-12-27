// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import prettier from 'prettier';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import names from '../fixtures/manifest/names.json';
import { build, check, checkOnline, joinSigned, pin, pinTool } from './build.mjs';
import { split } from './minisign.mjs';
import { APP_HOSTS, isFolderName, isInnerPath, pinOf, shortLivedBuilds } from './rules.mjs';

const NOW = Date.parse('2027-01-10T00:00:00Z');
const COMMIT = 'a'.repeat(40);
const BRIDGE_FILE = 'engine/bridges/made-up-1/moonreel-bridge.sh';
const SCRIPT = Buffer.from('#!/bin/sh\n# made-up script\n');
const BRIDGE = Buffer.from('#!/bin/sh\n# made-up bridge\n');
const scriptAt = (commit) => `https://raw.githubusercontent.com/pystardust/ani-cli/${commit}/ani-cli`;
const bridgeAt = (commit) => `https://raw.githubusercontent.com/paukot/Moonreel/${commit}/${BRIDGE_FILE}`;

const pack = (change = {}) => ({
  id: '1.0-made-up-1',
  state: 'current',
  released_at: '2027-01-01T00:00:00Z',
  min_app_version: '0.1.0',
  ani_cli_version: '1.0',
  ani_cli_commit: COMMIT,
  provider: 'made-up',
  mode_scope: 'links',
  ani_cli: { urls: [scriptAt(COMMIT)], ...pinOf(SCRIPT) },
  bridge: { protocol: 1, urls: [bridgeAt(COMMIT)], ...pinOf(BRIDGE) },
  selftest_title: 'made-up title',
  ...change,
});
const newer = (change = {}) => pack({ id: '1.1-made-up-1', ani_cli_version: '1.1', ...change });
const tool = (change = {}) => ({
  version: '9.1',
  os: 'linux',
  arch: 'x86_64',
  urls: ['https://example.com/tool.tar.xz'],
  sha256: '0'.repeat(64),
  size: 10,
  archive: 'tar.xz',
  keep: ['top/bin/tool', 'top/lib/'],
  unpacked_size: 100,
  bin: [{ name: 'tool', path: 'top/bin/tool' }],
  ...change,
});
const ffmpeg = (day = '2026-11-30') =>
  tool({
    urls: [`https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-${day}-12-45/ffmpeg.tar.xz`],
    bin: [{ name: 'ffmpeg', path: 'top/bin/tool' }],
  });
const withFfmpeg = (day) => {
  const bin = ['ffmpeg', 'ffprobe'].map((name) => ({ name, path: 'top/bin/tool' }));
  return source({ tools: { ffmpeg: [{ ...ffmpeg(day), bin }] } });
};
const message = (change = {}) => ({
  id: 'outage',
  level: 'info',
  text: { en: 'Nothing needs to be done.' },
  ...change,
});
const source = (change = {}) => ({
  packs: [pack()],
  tools: {},
  upstream: { untested_url: scriptAt('master') },
  messages: [],
  ...change,
});

/** THROWAWAY keys, made for one test. */
function throwawayKey() {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
  const id = crypto.randomBytes(8);
  const line = Buffer.concat([Buffer.from('Ed'), id, Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url')]);
  const sign = (bytes, { algorithm = 'ED', comment = 'made-up' } = {}) => {
    const signed = algorithm === 'ED' ? crypto.createHash('blake2b512').update(bytes).digest() : bytes;
    const own = crypto.sign(null, signed, privateKey);
    const whole = crypto.sign(null, Buffer.concat([own, Buffer.from(comment)]), privateKey);
    const first = Buffer.concat([Buffer.from(algorithm), id, own]).toString('base64');
    return `untrusted comment: throwaway\n${first}\ntrusted comment: ${comment}\n${whole.toString('base64')}\n`;
  };
  return { pub: `untrusted comment: throwaway\n${line.toString('base64')}\n`, sign };
}

let root;
let keys;
const at = (file) => path.join(root, 'engine/manifest', file);
const write = (value) => fs.writeFileSync(at('manifest.source.json'), JSON.stringify(value));
const problemsOf = (value, options = {}) => {
  write(value);
  try {
    check(root, { now: NOW, ...options });
    return '';
  } catch (error) {
    return error.message;
  }
};
const show = () => BRIDGE;
const built = (options) => build(root, { now: NOW, show, ...options });
const publish = (key = 'current', options = {}) => {
  fs.writeFileSync(at('out/manifest.json.minisig'), keys[key].sign(fs.readFileSync(at('out/manifest.json'))));
  joinSigned(root, options);
  const kept = path.join(root, `${key}.signed`);
  fs.copyFileSync(at('out/engine-manifest.signed'), kept);
  return kept;
};

beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'engine-manifest-test-'));
  fs.mkdirSync(at('keys'), { recursive: true });
  fs.mkdirSync(path.dirname(path.join(root, BRIDGE_FILE)), { recursive: true });
  fs.writeFileSync(path.join(root, BRIDGE_FILE), BRIDGE);
  fs.writeFileSync(at('min-sequence'), '0\n');
  keys = { current: throwawayKey(), spare: throwawayKey() };
  for (const [name, { pub }] of Object.entries(keys)) fs.writeFileSync(at(`keys/${name}.pub`), pub);
  const { state: _, bridge, ani_cli, ...bundled } = pack();
  const { urls: __, ...pinned } = bridge;
  fs.writeFileSync(
    at('bundled.json'),
    JSON.stringify({ ...bundled, ani_cli, bridge: { ...pinned, path: BRIDGE_FILE } }),
  );
  write(source());
});
afterEach(() => {
  fs.rmSync(root, { recursive: true, force: true });
});

describe('names', () => {
  it.each(names.folders.good)('%j can name a folder', (name) => expect(isFolderName(name)).toBe(true));
  it.each(names.folders.bad)('%j cannot name a folder', (name) => expect(isFolderName(name)).toBe(false));
  it.each(names.paths.good)('%j is a path inside', (name) => expect(isInnerPath(name)).toBe(true));
  it.each(names.paths.bad)('%j is no path inside', (name) => expect(isInnerPath(name)).toBe(false));
});

describe('--check', () => {
  it('takes a list with everything in it', () => {
    const everything = source({
      packs: [
        pack({
          state: 'superseded',
          max_app_version: null,
          notes: 'Made up.',
          bridge: { ...pack().bridge, urls: [bridgeAt(COMMIT), 'https://mirror.example.com/bridge'] },
        }),
        newer({ max_app_version: '0.9.999' }),
        newer({ id: '1.2-made-up-1', ani_cli_version: '1.2', min_app_version: '0.9.1000', bridge: undefined }),
      ],
      tools: {
        tool: [tool()],
        single: [tool({ archive: 'none', keep: null, unpacked_size: null })],
      },
      messages: [message({ until: '2027-02-01T00:00:00Z' })],
    });
    expect(problemsOf(everything)).toBe('');
  });

  it.each([
    ['a missing field', { packs: [pack({ provider: undefined })] }, 'provider: missing'],
    ['an unknown field', { packs: [pack({ stat: 'x' })] }, 'stat: no such field'],
    ['a wrong type', { packs: [pack({ ani_cli_version: 5 })] }, 'ani_cli_version'],
    ['an unknown state', { packs: [pack({ state: 'old' })] }, 'one of current, superseded, revoked'],
    ['an ID outside the rules', { packs: [pack({ id: '../x' })] }, '.id'],
    ['an ID of another version', { packs: [pack(), newer({ id: '1.0-made-up-2', state: 'superseded' })] }, 'the ID is'],
    ['an ID twice', { packs: [pack(), pack({ state: 'superseded' })] }, '1.0-made-up-1 twice'],
    ['a size of 0', { packs: [pack({ ani_cli: { ...pack().ani_cli, size: 0 } })] }, 'ani_cli.size'],
    ['no address', { packs: [pack({ ani_cli: { ...pack().ani_cli, urls: [] } })] }, 'urls: empty'],
    [
      'an address without encryption',
      { packs: [pack({ ani_cli: { ...pack().ani_cli, urls: [scriptAt(COMMIT).replace('https', 'http')] } })] },
      'an https address',
    ],
    ['a port', { tools: { tool: [tool({ urls: ['https://example.com:8443/tool.tar.xz'] })] } }, 'no port'],
    ['an IP address', { tools: { tool: [tool({ urls: ['https://10.0.0.1/tool.tar.xz'] })] } }, 'a public name'],
    ['another IP address', { tools: { tool: [tool({ urls: ['https://[::1]/tool.tar.xz'] })] } }, 'a public name'],
    ['a name of a network', { tools: { tool: [tool({ urls: ['https://nas.local/tool.tar.xz'] })] } }, 'a public name'],
    ['an archive that the app cannot unpack', { tools: { tool: [tool({ archive: '7z' })] } }, 'one of none, zip'],
    [
      'a script from another commit',
      { packs: [pack({ ani_cli: { ...pack().ani_cli, urls: [scriptAt('b'.repeat(40))] } })] },
      "not upstream's repository",
    ],
    [
      'a bridge from another repository',
      { packs: [pack({ bridge: { ...pack().bridge, urls: [bridgeAt(COMMIT).replace('paukot', 'other')] } })] },
      'the first is not a bridge of this repository',
    ],
    [
      'another bridge than the repository has',
      { packs: [pack(), newer({ state: 'superseded', bridge: { ...pack().bridge, size: 3 } })] },
      `has ${BRIDGE.length} bytes`,
    ],
    ['two current packs for one app version', { packs: [pack(), newer()] }, 'both current'],
    ['no current pack', { packs: [pack({ state: 'revoked' })] }, 'none is current'],
    ['a release in the future', { packs: [pack({ released_at: '2027-02-01T00:00:00Z' })] }, 'in the future'],
    ['a day that does not exist', { packs: [pack({ released_at: '2026-02-30T00:00:00Z' })] }, 'a time'],
    ['app versions that nothing fits', { packs: [pack({ max_app_version: '0.0.9' })] }, 'for no app version'],
    ['a list without the bundled pack', { packs: [newer()] }, 'the bundled pack 1.0-made-up-1 is not listed'],
    [
      'a bundled pack with other words',
      { packs: [pack({ selftest_title: 'x' })] },
      'selftest_title: differs from bundled.json',
    ],
    [
      'an escape hatch elsewhere',
      { upstream: { untested_url: 'https://example.com/ani-cli' } },
      "upstream's repository",
    ],
    ['a message without English', { messages: [message({ text: { pl: 'Nic.' } })] }, 'en: missing'],
    ['a long message', { messages: [message({ text: { en: 'a'.repeat(301) } })] }, 'at most 300'],
    ['markup', { messages: [message({ text: { en: '<b>Wait</b>' } })] }, 'no markup'],
    ['a link', { messages: [message({ text: { en: 'See https://example.com' } })] }, 'no link'],
    ['a level that no app knows', { messages: [message({ level: 'warn' })] }, 'one of info, warning'],
    ['a tool of another system', { tools: { tool: [tool({ os: 'windows' })] } }, 'one of linux'],
    ['a tool of another processor', { tools: { tool: [tool({ arch: 'aarch64' })] } }, 'one of x86_64'],
    ['a tool twice', { tools: { tool: [tool(), tool({ version: '9.2' })] } }, 'linux x86_64 twice'],
    ['a path out of the archive', { tools: { tool: [tool({ keep: ['../x'] })] } }, 'keep'],
    [
      'an archive without its unpacked size',
      { tools: { tool: [tool({ unpacked_size: null })] } },
      'unpacked_size: missing',
    ],
    ['a single file that grows', { tools: { tool: [tool({ archive: 'none' })] } }, 'not packed'],
    ['a nonfree build', { tools: { tool: [tool({ urls: ['https://example.com/nonfree.zip'] })] } }, 'nonfree'],
    [
      'the address of whatever is newest',
      { tools: { tool: [tool({ urls: ['https://example.com/releases/latest/download/tool.tar.xz'] })] } },
      '"latest"',
    ],
    ['a program that is not unpacked', { tools: { tool: [tool({ keep: ['top/lib/'] })] } }, 'leaves out top/bin/tool'],
    ['ffmpeg without ffprobe', { tools: { ffmpeg: [ffmpeg()] } }, 'ffprobe is missing'],
    ['a build that will be deleted', { tools: { ffmpeg: [ffmpeg('2026-11-27')] } }, 'last build of a month'],
    [
      'ffmpeg from elsewhere',
      { tools: { ffmpeg: [{ ...ffmpeg(), urls: ['https://example.com/ffmpeg.tar.xz'] }] } },
      'last build of a month',
    ],
  ])('refuses %s', (_, change, problem) => {
    expect(problemsOf(source(change))).toContain(problem);
  });

  it.each([
    ['2026-12-31', NOW, false, ''],
    ['2027-01-31', Date.parse('2027-01-31T23:59:59Z'), false, '--short-lived'],
    ['2027-01-31', Date.parse('2027-02-01T00:00:00Z'), false, ''],
    ['2027-01-09', NOW, false, '--short-lived'],
    ['2027-01-09', NOW, true, ''],
    ['2027-01-09', Date.parse('2027-01-22T23:59:59Z'), true, ''],
    ['2027-01-09', Date.parse('2027-01-23T00:00:00Z'), true, 'last build of a month'],
    ['2027-01-25', Date.parse('2027-02-01T00:00:00Z'), true, 'last build of a month'],
    ['2026-12-28', NOW, true, 'last build of a month'],
  ])('takes a build of %s only if it lasts, or when told', (day, now, shortLived, problem) => {
    const problems = problemsOf(withFfmpeg(day), { now, shortLived });
    if (problem) expect(problems).toContain(problem);
    else expect(problems).toBe('');
  });

  it('says how long the address of a build holds', () => {
    const tools = { ffmpeg: [ffmpeg('2027-01-09'), ffmpeg('2026-12-31'), ffmpeg('2026-12-20')] };
    const at = 'tools.ffmpeg[linux x86_64]';
    expect(shortLivedBuilds(source({ tools }), NOW)).toEqual([
      { at, until: '2027-01-23', isOver: false },
      { at, until: '2027-01-03', isOver: true },
    ]);
  });

  it('lets a build whose time is over pass in CI, and never when a list is built', () => {
    const late = { now: Date.parse('2027-01-30T00:00:00Z'), shortLived: true };
    expect(problemsOf(withFfmpeg('2027-01-05'), { ...late, withOver: true })).toBe('');
    expect(() => built({ ...late, first: true })).toThrow('last build of a month');
  });

  it('names every problem at once', () => {
    const problems = problemsOf(source({ packs: [pack({ provider: undefined, state: 'old' })] }));
    expect(problems.split('\n')).toHaveLength(2);
  });

  it.each([
    ['between two current packs', [pack({ max_app_version: '0.1.5' }), newer({ min_app_version: '0.2.0' })]],
    ['after the last one', [pack({ max_app_version: '0.1.5' })]],
  ])('takes app versions that no pack is for: %s', (_, packs) => {
    expect(problemsOf(source({ packs }))).toBe('');
  });

  const revoked = pack({ state: 'revoked' });
  it.each([
    ['all of them', [revoked], ['from 0.1.0']],
    ['the older ones', [revoked, newer({ min_app_version: '0.2.0' })], ['from 0.1.0 to below 0.2.0']],
    ['the later ones', [revoked, newer({ max_app_version: '0.2.0' })], ['from 0.2.1']],
    [
      'some in between',
      [revoked, newer({ max_app_version: '0.9.9' }), newer({ id: '1.1-made-up-2', min_app_version: '0.10.0' })],
      ['from 0.9.10 to below 0.10.0'],
    ],
    [
      'both ends',
      [revoked, newer({ min_app_version: '0.2.0', max_app_version: '0.3.0' })],
      ['from 0.1.0 to below 0.2.0', 'from 0.3.1'],
    ],
    [
      'those of a superseded pack',
      [pack({ state: 'superseded', max_app_version: '0.1.5' }), newer({ min_app_version: '0.3.0' })],
      ['from 0.1.0 to below 0.3.0'],
    ],
    [
      'those after a withdrawn pack that ends',
      [pack({ state: 'revoked', max_app_version: '0.1.5' }), newer({ min_app_version: '0.2.0' })],
      ['from 0.1.0 to below 0.2.0'],
    ],
    ['all after the last pack', [pack({ state: 'revoked', max_app_version: '0.1.5' })], ['from 0.1.0']],
  ])('leaves app versions without a current pack only when told to: %s', (_, packs, versions) => {
    const expected = versions.map((range) => `packs: none is current for the app ${range} (--without-current)`);
    expect(problemsOf(source({ packs })).split('\n')).toEqual(expected);
    expect(problemsOf(source({ packs }), { withoutCurrent: true })).toBe('');
  });
});

describe('--check --online', () => {
  const served = { [scriptAt(COMMIT)]: SCRIPT, [bridgeAt(COMMIT)]: BRIDGE };
  const get = (files) => async (url) => new Response(files[url] ?? 'missing', { status: files[url] ? 200 : 404 });

  it('compares what every address gives', async () => {
    await expect(checkOnline(source(), get(served))).resolves.toBe(2);
  });

  it('names each address that gives something else', async () => {
    const changed = { [scriptAt(COMMIT)]: Buffer.from('changed') };
    const problems = await checkOnline(source(), get(changed)).catch((error) => error.message);
    expect(problems).toContain(`${scriptAt(COMMIT)}: 7 bytes`);
    expect(problems).toContain(`${bridgeAt(COMMIT)}: HTTP 404`);
  });

  describe('of a tool', () => {
    const FILE = Buffer.from('made-up archive');
    const FIRST = 'https://example.com/tool.tar.xz';
    const online = (redirects) =>
      checkOnline(source({ tools: { tool: [tool(pinOf(FILE))] } }), async (url) => {
        if (redirects[url]) return new Response('moved', { status: 302, headers: { location: redirects[url] } });
        const files = { ...served, 'https://example.com/moved': FILE, 'https://github.com/moved': FILE };
        return get(files)(url);
      });

    it('follows a redirect where the app does', async () => {
      await expect(online({ [FIRST]: '/moved' })).resolves.toBe(3);
      await expect(
        online({ [FIRST]: 'https://example.com/again', 'https://example.com/again': 'https://github.com/moved' }),
      ).resolves.toBe(3);
    });

    it.each(['https://elsewhere.example.com/moved', 'http://example.com/moved', 'https://github.com:8443/moved'])(
      'does not go to %s',
      async (location) => {
        await expect(online({ [FIRST]: location })).rejects.toThrow('where the app does not go');
      },
    );

    it('ends a circle', async () => {
      await expect(online({ [FIRST]: FIRST })).rejects.toThrow('more than 10 redirects');
    });
  });

  it('knows the hosts of the app', () => {
    const code = fs.readFileSync(new URL('../../crates/common/src/http.rs', import.meta.url), 'utf8');
    const [, hosts] = /ALLOWED_HOSTS: &\[&str\] = &\[([^\]]*)\]/.exec(code);
    expect(APP_HOSTS).toEqual([...hosts.matchAll(/"([^"]+)"/g)].map(([, host]) => host));
  });

  it('stops reading what is too long', async () => {
    const endless = { ...served, [scriptAt(COMMIT)]: Buffer.alloc(10_000) };
    await expect(checkOnline(source(), get(endless))).rejects.toThrow('more than the');
  });
});

describe('--pin', () => {
  it('writes the checksums of the script on disk and of the bridge', async () => {
    const empty = { sha256: '', size: 0 };
    const { ani_cli, bridge } = pack();
    write(source({ packs: [pack({ ani_cli: { ...ani_cli, ...empty }, bridge: { ...bridge, ...empty } })] }));
    fs.writeFileSync(path.join(root, 'read-before'), SCRIPT);

    await pin(root, '1.0-made-up-1', path.join(root, 'read-before'));
    expect(JSON.parse(fs.readFileSync(at('manifest.source.json'), 'utf8'))).toEqual(source());
  });

  it('needs an entry', async () => {
    await expect(pin(root, '2.0-made-up-1', path.join(root, BRIDGE_FILE))).rejects.toThrow('has no pack');
  });
});

describe('--pin-tool', () => {
  const FILE = Buffer.from('made-up archive');
  const pinned = async (entry) => {
    write(source({ tools: { tool: [entry, tool({ arch: 'aarch64' })] } }));
    fs.writeFileSync(path.join(root, 'downloaded'), FILE);
    await pinTool(root, 'tool', 'linux', 'x86_64', path.join(root, 'downloaded'));
    return JSON.parse(fs.readFileSync(at('manifest.source.json'), 'utf8')).tools.tool;
  };

  it('writes the checksum of another file and forgets how large the one before was unpacked', async () => {
    const [entry, other] = await pinned(tool());
    expect(entry).toEqual(tool({ ...pinOf(FILE), unpacked_size: null }));
    expect(other).toEqual(tool({ arch: 'aarch64' }));
  });

  it('writes the file as the format check wants it', async () => {
    await pinned(tool());
    const written = fs.readFileSync(at('manifest.source.json'), 'utf8');
    await expect(prettier.check(written, { filepath: at('manifest.source.json') })).resolves.toBe(true);
  });

  it('leaves the unpacked size of the same file', async () => {
    expect((await pinned(tool(pinOf(FILE))))[0].unpacked_size).toBe(100);
  });

  it('needs an entry', async () => {
    write(source({ tools: { tool: [tool()] } }));
    await expect(pinTool(root, 'tool', 'windows', 'x86_64', at('manifest.source.json'))).rejects.toThrow(
      'write its entry first',
    );
  });
});

describe('--build and --join', () => {
  it('raises the sequence and joins what the current key signed', () => {
    expect(built({ first: true })).toMatchObject({ sequence: 1 });
    const previous = publish();
    write(source({ packs: [pack({ state: 'superseded' }), newer()] }));
    expect(built({ previous })).toEqual({ sequence: 2, previousBy: 'current' });

    const list = JSON.parse(split(fs.readFileSync(publish())).json);
    expect(list).toMatchObject({ schema: 1, sequence: 2, generated_at: '2027-01-10T00:00:00Z' });
    expect(list.packs.map(({ id }) => id)).toEqual(['1.0-made-up-1', '1.1-made-up-1']);
  });

  it('starts above the lowest sequence that the app takes', () => {
    fs.writeFileSync(at('min-sequence'), '7\n');
    expect(built({ first: true }).sequence).toBe(8);
  });

  it.each([Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER - 1, 1_000_001, undefined])(
    'does not go on from the sequence %s',
    (sequence) => {
      built({ first: true });
      const list = JSON.parse(fs.readFileSync(at('out/manifest.json'), 'utf8'));
      fs.writeFileSync(at('out/manifest.json'), JSON.stringify({ ...list, sequence }));
      const previous = publish();
      expect(() => built({ previous })).toThrow('When a key is lost or stolen');
    },
  );

  it('asks where the list comes from', () => {
    expect(() => built({})).toThrow('--previous');
  });

  it('says when no key here signed the previous list', () => {
    built({ first: true });
    const previous = publish();
    fs.writeFileSync(at('keys/current.pub'), throwawayKey().pub);
    expect(built({ previous }).previousBy).toBeNull();
  });

  it.each([
    ['a pack that disappeared', [pack()], '--drop 1.1-made-up-1', { drop: ['1.1-made-up-1'] }],
    [
      'a pack that is no longer revoked',
      [pack(), newer({ state: 'superseded' })],
      '--unrevoke',
      { unrevoke: ['1.1-made-up-1'] },
    ],
  ])('refuses %s unless told', (_, packs, problem, allowed) => {
    write(source({ packs: [pack(), newer({ state: 'revoked' })] }));
    built({ first: true });
    const previous = publish();
    write(source({ packs }));
    expect(() => built({ previous })).toThrow(problem);
    expect(built({ previous, ...allowed }).sequence).toBe(2);
  });

  it('refuses other files under a known ID', () => {
    write(source({ packs: [pack(), newer({ state: 'superseded' })] }));
    built({ first: true });
    const previous = publish();
    const other = { ...pack().ani_cli, sha256: '0'.repeat(64) };
    write(source({ packs: [pack(), newer({ state: 'superseded', ani_cli: other })] }));
    expect(() => built({ previous })).toThrow('other files under a known ID');
  });

  it('refuses a bridge that its commit does not have', () => {
    expect(() => built({ first: true, show: () => Buffer.from('older') })).toThrow('is another file at');
    const missing = () => {
      throw new Error('unknown commit');
    };
    expect(() => built({ first: true, show: missing })).toThrow('cannot be read at');
  });

  it('takes the spare key only when told, and then nothing else', () => {
    built({ first: true });
    expect(() => publish('spare')).toThrow('retires the current one');
    expect(() => publish('current', { spare: true })).toThrow('not with the spare one');
    expect(() => publish('spare', { spare: true })).not.toThrow();
  });

  it('refuses the current key once the previous list is signed with the spare one', () => {
    built({ first: true });
    const previous = publish('spare', { spare: true });
    expect(built({ previous })).toEqual({ sequence: 2, previousBy: 'spare' });
    expect(() => publish('current')).toThrow('which the previous list has retired');
    expect(() => publish('spare', { spare: true })).not.toThrow();
  });

  it('takes the former spare key as the current one after the change of keys', () => {
    built({ first: true });
    const previous = publish('spare', { spare: true });
    keys = { current: keys.spare, spare: throwawayKey() };
    for (const [name, { pub }] of Object.entries(keys)) fs.writeFileSync(at(`keys/${name}.pub`), pub);
    expect(built({ previous })).toEqual({ sequence: 2, previousBy: 'current' });
    expect(() => publish()).not.toThrow();
  });

  it.each([
    ['another key', (list) => throwawayKey().sign(list)],
    ['the old way', (list) => keys.current.sign(list, { algorithm: 'Ed' })],
    ['another list', () => keys.current.sign(Buffer.from('{}'))],
    ['a changed comment', (list) => keys.current.sign(list).replace('trusted comment: made-up', 'trusted comment: x')],
    ['nothing', () => ''],
  ])('refuses a signature by %s', (_, sign) => {
    built({ first: true });
    fs.writeFileSync(at('out/manifest.json.minisig'), sign(fs.readFileSync(at('out/manifest.json'))));
    expect(() => joinSigned(root)).toThrow('by none of the keys');
  });

  it('refuses every signature while the keys are placeholders', () => {
    for (const name of ['current', 'spare']) fs.writeFileSync(at(`keys/${name}.pub`), 'PLACEHOLDER: not a key.\n');
    built({ first: true });
    expect(() => publish()).toThrow('by none of the keys');
  });
});
