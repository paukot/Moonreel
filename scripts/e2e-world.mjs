// SPDX-License-Identifier: GPL-3.0-or-later
// What a flow of scripts/e2e.mjs runs against, all of it made up and all of it in the flow's own
// folder: the engine pack, the clip with its mock AniList, a player and download tools that write
// down what they are told, and a signed list of engine packs (docs/15-testing.md, End-to-end).
import { createHash, generateKeyPairSync, randomBytes, sign } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { join } from '../engine/manifest/minisign.mjs';
import { makeClip, makePoster, serveClip, writePack } from './e2e-pack.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));

/** The programs of this machine that the engine runs. The player and the download tools are fakes. */
const OF_THE_MACHINE = ['sh', 'sed', 'grep', 'curl'];

function searchPath(folder, programs) {
  const bin = path.join(folder, 'bin');
  fs.mkdirSync(bin);
  for (const name of OF_THE_MACHINE) {
    fs.symlinkSync(['/usr/bin', '/bin'].map((at) => path.join(at, name)).find(fs.existsSync), path.join(bin, name));
  }
  fs.symlinkSync(programs.mpv, path.join(bin, 'mpv'));
  for (const name of ['yt-dlp', 'ffmpeg', 'ffprobe']) fs.symlinkSync(programs.tool, path.join(bin, name));
  return bin;
}

/**
 * Sets the world up in `folder`. `programs` are the built fakes, `scenario` is the one of
 * scripts/e2e-pack.mjs that the engine starts with.
 */
export async function makeWorld(folder, programs, scenario = 'ok') {
  const clip = path.join(folder, 'clip.mp4');
  const poster = path.join(folder, 'poster.png');
  makeClip(clip);
  makePoster(poster);
  const served = await serveClip(clip, poster);
  const data = path.join(folder, 'data');
  const mpvLog = path.join(folder, 'mpv.log');
  return {
    data,
    served,
    env: {
      MOONREEL_E2E_DATA_DIR: data,
      MOONREEL_E2E_PACK: writePack(root, scenario, path.join(folder, 'pack'), served.url),
      MOONREEL_E2E_ANILIST: served.address,
      MOONREEL_E2E_SEARCH_PATH: searchPath(folder, programs),
      FAKE_MPV_LOG: mpvLog,
    },
    /** What the player was told, in order: each command as it came over the socket. */
    told: () => {
      const lines = fs.existsSync(mpvLog) ? fs.readFileSync(mpvLog, 'utf8').split('\n') : [];
      return lines.filter((line) => /^[[{]/.test(line)).map((line) => JSON.parse(line));
    },
  };
}

/** The key pair of a list, made for one run: what it signs is trusted by nothing else. */
function throwawayKey() {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519');
  const id = randomBytes(8);
  const bytes = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url');
  const line = Buffer.concat([Buffer.from('Ed'), id, bytes]).toString('base64');
  /** The text of a `.minisig` file for these bytes, as `minisign -S -H` writes it. */
  const signature = (content) => {
    const own = sign(null, createHash('blake2b512').update(content).digest(), privateKey);
    const comment = 'made up';
    return [
      'untrusted comment: made up',
      Buffer.concat([Buffer.from('ED'), id, own]).toString('base64'),
      `trusted comment: ${comment}`,
      sign(null, Buffer.concat([own, Buffer.from(comment)]), privateKey).toString('base64'),
    ].join('\n');
  };
  return { line, signature };
}

/**
 * The server with the signed list of engine packs, on this machine. It starts with an empty
 * list. `offer` puts a checked pack into the next one, made of the script and the bridge in the
 * folder of a made-up pack.
 */
export async function serveList() {
  const key = throwawayKey();
  const files = new Map();
  const asked = [];
  let sequence = 0;
  const publish = (packs) => {
    sequence += 1;
    const list = { schema: 1, sequence, generated_at: new Date().toISOString(), packs };
    const json = Buffer.from(JSON.stringify(list, null, 2));
    files.set('/engine-manifest.signed', join(key.signature(json), json));
  };
  publish([]);
  const server = http.createServer((request, response) => {
    asked.push(request.url);
    const file = files.get(request.url);
    response.writeHead(file ? 200 : 404).end(file);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const address = `127.0.0.1:${server.address().port}`;

  return {
    env: { MOONREEL_E2E_MANIFEST: address, MOONREEL_E2E_MANIFEST_KEY: key.line },
    asked,
    offer: (id, folder) => {
      const made = JSON.parse(fs.readFileSync(path.join(folder, 'pack.json'), 'utf8'));
      const file = (name) => {
        const content = fs.readFileSync(path.join(folder, name));
        files.set(`/${id}/${name}`, content);
        const sha256 = createHash('sha256').update(content).digest('hex');
        return { urls: [`http://${address}/${id}/${name}`], sha256, size: content.length };
      };
      publish([
        {
          id,
          state: 'current',
          // Later than the pack the app runs, so that it is the newer one.
          released_at: new Date(Date.now() + 60_000).toISOString(),
          min_app_version: made.min_app_version,
          ani_cli_version: made.ani_cli_version,
          ani_cli_commit: made.ani_cli_commit,
          provider: made.provider,
          mode_scope: made.mode_scope,
          ani_cli: file('ani-cli'),
          bridge: { ...file('moonreel-bridge.sh'), protocol: made.bridge_protocol },
          selftest_title: 'Tou no Akari',
        },
      ]);
    },
  };
}
