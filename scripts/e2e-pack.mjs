#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Writes a made-up engine pack for an `e2e` build of the app (docs/15-testing.md,
// End-to-end): a fake script of engine/fixtures/, the real bridge and a pack.json with fresh
// checksums. For `ok` it also makes a clip and a poster and serves them until stopped, and
// with them a mock AniList that answers the queries the app sends with one made-up show, and
// answers as AniSkip with an intro in every episode. Nothing here reaches the network.
//
//   node scripts/e2e-pack.mjs <scenario> [folder]
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const CLIP_SECONDS = 90;
const INTRO = { interval: { startTime: 10, endTime: 40 }, skipType: 'op', episodeLength: CLIP_SECONDS };
const FIXTURES = 'engine/fixtures/fake-ani-cli';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

function script(root, scenario, clipUrl) {
  const fixture = (name) => fs.readFileSync(path.join(root, FIXTURES, name, 'ani-cli'), 'utf8');
  // Every query finds a show, and its episodes are the clip.
  if (scenario === 'ok') return fixture('e2e').replace('@CLIP@', clipUrl);
  // A script of fallback mode, with a marker but none of the functions the bridge calls.
  if (scenario === 'renamed-function') return fixture('fallback').replace(/^mode=sub$/m, '# MAIN\nmode=sub');
  const known = fs.readdirSync(path.join(root, FIXTURES));
  if (!known.includes(scenario)) {
    throw new Error(`no scenario "${scenario}": use one of ${['ok', ...known].join(', ')}`);
  }
  return fixture(scenario);
}

/** Writes `<out>/<pack id>/` and returns that folder. */
export function writePack(root, scenario, out, clipUrl) {
  const pin = JSON.parse(fs.readFileSync(path.join(root, 'engine/manifest/bundled.json'), 'utf8'));
  const content = script(root, scenario, clipUrl);
  const bridge = fs.readFileSync(path.join(root, pin.bridge.path));
  // The provider is what an `e2e` build knows a made-up pack by.
  const description = {
    id: `${pin.ani_cli_version}-e2e-1`,
    ani_cli_version: pin.ani_cli_version,
    ani_cli_commit: '0'.repeat(40),
    ani_cli_sha256: sha256(content),
    provider: 'e2e',
    bridge_protocol: pin.bridge.protocol,
    bridge_sha256: sha256(bridge),
    mode_scope: pin.mode_scope,
    min_app_version: pin.min_app_version,
    origin: 'bundled',
    installed_at: new Date().toISOString(),
  };
  const folder = path.join(out, description.id);
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(path.join(folder, 'ani-cli'), content);
  fs.writeFileSync(path.join(folder, 'moonreel-bridge.sh'), bridge);
  fs.writeFileSync(path.join(folder, 'pack.json'), `${JSON.stringify(description, null, 2)}\n`);
  return folder;
}

/** The bytes a `Range` header asks for, or null when the file does not have them. */
function range(header, size) {
  const [, from, to] = /^bytes=(\d*)-(\d*)$/.exec(header) ?? [];
  if (!from && !to) return null;
  // `-n` is the last n bytes.
  const start = from ? Number(from) : Math.max(size - Number(to), 0);
  const end = from && to ? Math.min(Number(to), size - 1) : size - 1;
  return start <= end ? { start, end } : null;
}

/** A show as AniList answers the query of its page, whichever show is asked for. */
const media = (id, posterUrl) => ({
  id,
  idMal: id,
  title: { romaji: 'Tou no Akari', english: 'The Light in the Tower', native: null },
  synonyms: [],
  format: 'TV',
  status: 'FINISHED',
  episodes: 3,
  duration: 2,
  season: 'FALL',
  seasonYear: 2026,
  averageScore: 80,
  genres: ['Drama'],
  coverImage: { large: posterUrl, extraLarge: posterUrl, color: '#2f4858' },
  nextAiringEpisode: null,
  isAdult: false,
  description: 'A made-up show.',
  bannerImage: null,
  startDate: { year: 2026, month: 10, day: 1 },
  endDate: null,
  relations: { edges: [] },
});

/** The one show of the lists of Home and Browse, and of every title search. */
const LISTED = 1;

/** The data of a query that the app sends, or null for one the mock does not know. */
function answerTo(query, variables, posterUrl) {
  const shows = (ids) => ({ media: ids.map((id) => media(id, posterUrl)) });
  if (query.includes('Media(id: $id')) return { Media: media(variables.id, posterUrl) };
  if (query.includes('id_in: $ids')) return { Page: shows(variables.ids) };
  if (query.includes('GenreCollection')) return { GenreCollection: ['Drama'] };
  // The pages that have a name of their own: the lists of Home, and each title of a search.
  const named = [...query.matchAll(/(trending|season|q\d+): Page\(/g)];
  return named.length ? Object.fromEntries(named.map(([, name]) => [name, shows([LISTED])])) : null;
}

/** The mock AniList. A query that the app does not send is refused. */
function graphql(request, response, posterUrl) {
  let body = '';
  request.setEncoding('utf8');
  request.on('data', (part) => (body += part));
  request.on('end', () => {
    const { query, variables } = JSON.parse(body);
    const data = answerTo(query, variables, posterUrl);
    const answer = data ? { data } : { errors: [{ message: 'the mock does not know this query', status: 400 }] };
    response.writeHead(data ? 200 : 400, { 'content-type': 'application/json' }).end(JSON.stringify(answer));
  });
}

/** The mock AniSkip, which the same server stands in for. */
function skipTimes(response) {
  const answer = JSON.stringify({ found: true, results: [INTRO] });
  response.writeHead(200, { 'content-type': 'application/json' }).end(answer);
}

/**
 * Serves the clip on 127.0.0.1, in parts too: a player seeks by asking for one. With a
 * poster, the server is the mock AniList as well.
 */
export async function serveClip(file, poster) {
  const server = http.createServer((request, response) => {
    const here = `http://127.0.0.1:${server.address().port}`;
    if (poster && request.url === '/graphql' && request.method === 'POST') {
      graphql(request, response, `${here}/poster.png`);
      return;
    }
    if (poster && request.url.startsWith('/v2/skip-times/')) {
      skipTimes(response);
      return;
    }
    if (poster && request.url === '/poster.png') {
      response.writeHead(200, { 'content-type': 'image/png' }).end(fs.readFileSync(poster));
      return;
    }
    const { size } = fs.statSync(file);
    const asked = request.headers.range;
    const part = asked ? range(asked, size) : { start: 0, end: size - 1 };
    if (!part) {
      response.writeHead(416, { 'content-range': `bytes */${size}` }).end();
      return;
    }
    response.writeHead(asked ? 206 : 200, {
      'content-type': 'video/mp4',
      'content-length': part.end - part.start + 1,
      'accept-ranges': 'bytes',
      ...(asked && { 'content-range': `bytes ${part.start}-${part.end}/${size}` }),
    });
    if (request.method === 'HEAD') response.end();
    // A player that seeks drops the connection, which ends the read.
    else fs.createReadStream(file, part).pipe(response);
  });
  await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
  const address = `127.0.0.1:${server.address().port}`;
  return {
    url: `http://${address}/clip.mp4`,
    address,
    // Also what a player still holds open, so that nothing answers afterwards.
    close: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}

const source = (input) => ['-f', 'lavfi', '-i', input];

function ffmpeg(args) {
  const made = spawnSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args], { stdio: 'inherit' });
  if (made.error) throw new Error(`ffmpeg is needed for the clip: ${made.error.message}`);
  if (made.status !== 0) throw new Error('ffmpeg could not make the files of the pack');
}

export const makePoster = (file) => ffmpeg([...source('testsrc2=size=460x650'), '-frames:v', '1', file]);

export function makeClip(file) {
  ffmpeg([
    ...source('testsrc2=size=640x360:rate=24'),
    ...source('sine=frequency=330'),
    ...['-t', String(CLIP_SECONDS), '-c:v', 'mpeg4', '-q:v', '5', '-c:a', 'aac', '-movflags', '+faststart', file],
  ]);
}

async function main([scenario = 'ok', folder]) {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const out = folder ? path.resolve(folder) : fs.mkdtempSync(path.join(os.tmpdir(), 'moonreel-e2e-'));
  fs.mkdirSync(out, { recursive: true });
  let served;
  if (scenario === 'ok') {
    const clip = path.join(out, 'clip.mp4');
    const poster = path.join(out, 'poster.png');
    makeClip(clip);
    makePoster(poster);
    served = await serveClip(clip, poster);
  }
  const clipUrl = served?.url ?? '';
  const pack = writePack(root, scenario, path.join(out, 'pack'), clipUrl);
  console.log(`Run the app with this pack:\n`);
  // Without a mock server an `e2e` build asks nobody about its shows.
  const anilist = served ? ` MOONREEL_E2E_ANILIST=${served.address}` : '';
  console.log(`MOONREEL_E2E_DATA_DIR=${path.join(out, 'data')} MOONREEL_E2E_PACK=${pack}${anilist} \\`);
  console.log('  npm run tauri dev -- --features e2e');
  if (served) console.log(`\nServing the clip and the mock AniList at ${served.address} until stopped.`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    await main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
