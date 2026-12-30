// SPDX-License-Identifier: GPL-3.0-or-later
// What a flow of scripts/e2e.mjs runs against, all of it made up and all of it in the flow's own
// folder: a folder with anime, AniList and MyAnimeList, a player that writes down what it is told,
// and a browser that writes down where it is sent (docs/15-testing.md, End-to-end).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { serveServices } from './e2e-services.mjs';

/** Long enough to see it play, and over before a flow gives up. */
const CLIP_S = 12;

/** The files as they lie on a disk, by the folder they are in. */
const FILES = {
  'The Light in the Tower': [1, 2, 3].map((at) => `[Lantern] The Light in the Tower - 0${at} [360p].mkv`),
  'Harbour of Glass': [1, 2].map((at) => `Harbour of Glass - 0${at}.mkv`),
  'Paper Moon Express': ['Paper Moon Express (2024).mkv'],
};

function makeAnime(folder) {
  const clip = path.join(folder, 'clip.mkv');
  const picture = `testsrc2=size=640x360:rate=24:duration=${CLIP_S}`;
  const sound = `sine=frequency=220:duration=${CLIP_S}`;
  const inputs = [picture, sound].flatMap((made) => ['-f', 'lavfi', '-i', made]);
  execFileSync('ffmpeg', ['-v', 'error', ...inputs, '-c:v', 'mpeg4', '-q:v', '8', '-c:a', 'flac', clip]);
  const anime = path.join(folder, 'Anime');
  for (const [name, files] of Object.entries(FILES)) {
    fs.mkdirSync(path.join(anime, name), { recursive: true });
    for (const file of files) fs.copyFileSync(clip, path.join(anime, name, file));
  }
  return anime;
}

/** All that would tell of a file that was touched. */
const look = (folder) =>
  fs
    .readdirSync(folder, { recursive: true })
    .toSorted()
    .map((name) => {
      const { size, mtimeMs, ino, mode } = fs.statSync(path.join(folder, name));
      return [name, size, mtimeMs, ino, mode].join(' ');
    })
    .join('\n');

export async function makeWorld(folder, programs) {
  const anime = makeAnime(folder);
  const before = look(anime);
  const services = await serveServices();
  const mpvLog = path.join(folder, 'mpv.log');
  const browserLog = path.join(folder, 'browser.log');
  const bin = path.join(folder, 'bin');
  fs.mkdirSync(bin);
  fs.symlinkSync(programs.mpv, path.join(bin, 'mpv'));
  fs.writeFileSync(path.join(bin, 'xdg-open'), `#!/bin/sh\necho "$1" >>'${browserLog}'\n`, { mode: 0o755 });
  const lines = (file) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').filter(Boolean) : []);
  return {
    anime,
    services,
    env: {
      // Before the programs of this machine.
      PATH: `${bin}:${process.env.PATH}`,
      MOONREEL_E2E_DATA_DIR: path.join(folder, 'data'),
      MOONREEL_E2E_ANILIST: services.address,
      MOONREEL_E2E_FOLDER: anime,
      FAKE_MPV_LOG: mpvLog,
    },
    /** What the player was told, in order: each command as it came over the socket. */
    told: () =>
      lines(mpvLog)
        .filter((line) => /^[[{]/.test(line))
        .map((line) => JSON.parse(line)),
    /** The addresses that the browser was given. */
    opened: () => lines(browserLog).map((line) => new URL(line)),
    /** Whether every file of the user is as it was. */
    isUntouched: () => look(anime) === before,
  };
}
