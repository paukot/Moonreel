// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { serveClip, writePack } from './e2e-pack.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-e2e-pack-'));
afterAll(() => fs.rmSync(folder, { recursive: true, force: true }));

const CLIP = 'http://127.0.0.1:4321/clip.mp4';
const sha256 = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');
const read = (file) => fs.readFileSync(file, 'utf8');

const bridge = (pack, ...args) =>
  spawnSync('sh', [path.join(pack, 'moonreel-bridge.sh'), path.join(pack, 'ani-cli'), ...args], { encoding: 'utf8' });

describe('a test pack', () => {
  it('describes its two files, under a provider no real pack has', () => {
    const pack = writePack(root, 'ok', path.join(folder, 'described'), CLIP);
    const description = JSON.parse(read(path.join(pack, 'pack.json')));

    expect(path.basename(pack)).toBe(description.id);
    expect(description).toMatchObject({
      provider: 'e2e',
      origin: 'bundled',
      ani_cli_sha256: sha256(path.join(pack, 'ani-cli')),
      bridge_sha256: sha256(path.join(pack, 'moonreel-bridge.sh')),
    });
  });

  it('of `ok` finds a show with three episodes of the clip', () => {
    const pack = writePack(root, 'ok', path.join(folder, 'ok'), CLIP);

    expect(bridge(pack, 'selftest').status).toBe(0);
    expect(bridge(pack, 'search', 'one piece', 'sub').stdout).toContain('\tone piece\n');
    expect(bridge(pack, 'episodes', '1:e2e:1', 'sub').stdout).toContain('E\t1\nE\t2\nE\t3\nEND\t3');
    expect(bridge(pack, 'links', '1:e2e:1', '2', 'sub').stdout).toContain(CLIP);
  });

  it('of `renamed-function` does not fit the bridge', () => {
    const pack = writePack(root, 'renamed-function', path.join(folder, 'renamed'), CLIP);

    expect(bridge(pack, 'selftest').status).toBe(70);
    // The rest of the script is the one that can run in fallback mode.
    expect(read(path.join(pack, 'ani-cli'))).toContain('a real player would start');
  });

  it('of any other scenario holds that fake script as it is', () => {
    const pack = writePack(root, 'no-results', path.join(folder, 'other'), CLIP);

    expect(read(path.join(pack, 'ani-cli'))).toBe(
      read(path.join(root, 'engine/fixtures/fake-ani-cli/no-results/ani-cli')),
    );
  });

  it('is not written for a scenario that does not exist', () => {
    expect(() => writePack(root, 'nothing', path.join(folder, 'none'), CLIP)).toThrow(/renamed-function/);
  });
});

describe('the clip server', () => {
  const bytes = Buffer.from('0123456789');
  let server;
  beforeAll(async () => {
    const file = path.join(folder, 'clip');
    fs.writeFileSync(file, bytes);
    server = await serveClip(file);
  });
  afterAll(() => server.close());

  const get = async (range) => {
    const response = await fetch(server.url, range ? { headers: { range } } : {});
    return [response.status, response.headers.get('content-range'), await response.text()];
  };

  it('listens on this machine only', () => {
    expect(new URL(server.url).hostname).toBe('127.0.0.1');
  });

  it('gives the whole clip, or the part a player seeks to', async () => {
    expect(await get()).toEqual([200, null, '0123456789']);
    expect(await get('bytes=2-5')).toEqual([206, 'bytes 2-5/10', '2345']);
    expect(await get('bytes=7-')).toEqual([206, 'bytes 7-9/10', '789']);
    expect(await get('bytes=-3')).toEqual([206, 'bytes 7-9/10', '789']);
    expect(await get('bytes=20-')).toEqual([416, 'bytes */10', '']);
  });
});

describe('the mock AniList', () => {
  let server;
  beforeAll(async () => {
    const clip = path.join(folder, 'clip');
    const poster = path.join(folder, 'poster');
    fs.writeFileSync(clip, 'clip');
    fs.writeFileSync(poster, 'poster');
    server = await serveClip(clip, poster);
  });
  afterAll(() => server.close());

  const ask = (query) =>
    fetch(`http://${server.address}/graphql`, {
      method: 'POST',
      body: JSON.stringify({ query, variables: { id: 5 } }),
    });

  it('answers the query of a show page, with a poster it serves itself', async () => {
    const answer = await ask('query ($id: Int) { Media(id: $id, type: ANIME) { id } }');
    const show = (await answer.json()).data.Media;

    expect(show).toMatchObject({ id: 5, isAdult: false });
    expect(await (await fetch(show.coverImage.extraLarge)).text()).toBe('poster');
  });

  it('answers the lists of Home, the titles of a search and the shows of a watchlist', async () => {
    const data = async (query) => (await (await ask(query)).json()).data;

    expect(
      await data('query { trending: Page(perPage: 20) { media { id } } season: Page(perPage: 50) { media { id } } }'),
    ).toMatchObject({ trending: { media: [{ id: 1 }] }, season: { media: [{ id: 1 }] } });
    expect(await data('query ($t0: String) { q0: Page(perPage: 8) { media(search: $t0) { id } } }')).toMatchObject({
      q0: { media: [{ id: 1 }] },
    });
    const byIds = 'query ($ids: [Int]) { Page(perPage: 50) { media(id_in: $ids) { id } } }';
    const answer = await fetch(`http://${server.address}/graphql`, {
      method: 'POST',
      body: JSON.stringify({ query: byIds, variables: { ids: [3, 4] } }),
    });
    expect((await answer.json()).data.Page.media.map((show) => show.id)).toEqual([3, 4]);
  });

  it('knows an intro to skip in every episode, as AniSkip answers', async () => {
    const answer = await ask('query ($id: Int) { Media(id: $id, type: ANIME) { id } }');
    // Without MyAnimeList's number nobody is asked about a show.
    expect((await answer.json()).data.Media.idMal).toBe(5);

    const skip = await fetch(`http://${server.address}/v2/skip-times/5/2?types=op&episodeLength=0`);

    expect(await skip.json()).toEqual({
      found: true,
      results: [{ interval: { startTime: 10, endTime: 40 }, skipType: 'op', episodeLength: 90 }],
    });
  });

  it('refuses any other query', async () => {
    expect((await ask('query { Page { media { id } } }')).status).toBe(400);
  });
});
