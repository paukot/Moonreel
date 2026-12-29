// SPDX-License-Identifier: GPL-3.0-or-later
// What a flow of scripts/e2e.mjs runs against, all of it made up and all of it in the flow's own
// folder: the engine pack, the clip with its mock AniList, and a player that writes down what it is
// told (docs/15-testing.md, End-to-end).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { makeClip, makePoster, serveClip, writePack } from './e2e-pack.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));

/** The programs of this machine that the engine runs. The player is a fake. */
const OF_THE_MACHINE = ['sh', 'sed', 'grep', 'curl'];

function searchPath(folder, programs) {
  const bin = path.join(folder, 'bin');
  fs.mkdirSync(bin);
  for (const name of OF_THE_MACHINE) {
    fs.symlinkSync(['/usr/bin', '/bin'].map((at) => path.join(at, name)).find(fs.existsSync), path.join(bin, name));
  }
  fs.symlinkSync(programs.mpv, path.join(bin, 'mpv'));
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
