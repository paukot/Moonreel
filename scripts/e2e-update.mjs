#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Lets a built `e2e` app update itself, on Linux (docs/15-testing.md, End-to-end). It has to
// download the new version from a server here, take the old one's place, start again and go on with
// a download, and to refuse what is not signed for it. Then a damaged database has to be replaced
// by its backup, which starts the app again by the same way. Everything is in the given folder.
//
//   npm run tauri build -- --debug --no-bundle --features e2e
//   npm run tauri build -- --debug --no-bundle --features e2e --config '{"version":"0.1.1"}'
//   node scripts/e2e-update.mjs <old program> <new program> <folder>
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { openApp, running, runOffScreen, until } from './e2e-driver.mjs';
import { makeClip, makePoster, serveClip, writePack } from './e2e-pack.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const PASSWORD = 'made-up';

const sha256 = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');
const expect = (right, what) => {
  if (!right) throw new Error(what);
  console.log(`  ok: ${what}`);
};

/**
 * A plain program with the mark of an AppImage, in bytes that the system does not look at. With
 * its debug information it would be larger than the app takes.
 */
function asAppImage(program, file) {
  execFileSync('strip', ['--strip-debug', '-o', file, program]);
  const bytes = fs.readFileSync(file);
  Buffer.from('AI\x02').copy(bytes, 8);
  fs.writeFileSync(file, bytes, { mode: 0o755 });
  return file;
}

const signer = (args, env = {}) =>
  execFileSync(process.execPath, [path.join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'signer', ...args], {
    env: { ...process.env, ...env },
    stdio: 'ignore',
  });

function makeKey(file) {
  signer(['generate', '--ci', '--write-keys', file, '--password', PASSWORD]);
  return { secret: fs.readFileSync(file, 'utf8'), public: fs.readFileSync(`${file}.pub`, 'utf8') };
}

function sign(key, file, version) {
  signer(['sign', '--app-version', version, file], {
    TAURI_SIGNING_PRIVATE_KEY: key.secret,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: PASSWORD,
  });
  return fs.readFileSync(`${file}.sig`, 'utf8');
}

/** The lists, the new version, and a clip that stops halfway until it is let go. */
async function serve(folder, clip) {
  const state = { list: {}, file: '', isHeld: true, asked: [] };
  const half = fs.readFileSync(path.join(folder, 'clip.mp4'));
  const server = http.createServer((request, response) => {
    state.asked.push(`${request.headers.host}${request.url}`);
    if (request.url === '/beta.json' || request.url === '/stable.json') {
      response.end(JSON.stringify(state.list));
    } else if (request.url === '/app.AppImage') {
      response.writeHead(200, { 'content-length': fs.statSync(state.file).size });
      fs.createReadStream(state.file).pipe(response);
    } else if (request.url !== '/clip.mp4') {
      response.writeHead(404).end();
    } else if (state.isHeld && request.method === 'GET') {
      response.writeHead(200, { 'content-type': 'video/mp4', 'content-length': half.length });
      response.write(half.subarray(0, half.length / 2));
    } else {
      response.writeHead(302, { location: clip.url }).end();
    }
  });
  // Every address of 127.0.0.0/8, one of which stands for a foreign host.
  await new Promise((resolve) => server.listen(0, '0.0.0.0', resolve));
  return Object.assign(state, { port: server.address().port });
}

async function trial([oldProgram, newProgram, folder]) {
  makeClip(path.join(folder, 'clip.mp4'));
  makePoster(path.join(folder, 'poster.png'));
  const clip = await serveClip(path.join(folder, 'clip.mp4'), path.join(folder, 'poster.png'));
  const server = await serve(folder, clip);
  const here = `127.0.0.1:${server.port}`;
  const pack = writePack(root, 'ok', path.join(folder, 'pack'), `http://${here}/clip.mp4`);
  const [own, other] = ['own', 'other'].map((name) => makeKey(path.join(folder, name)));

  const image = path.join(folder, 'Moonreel.AppImage');
  const newImage = asAppImage(newProgram, path.join(folder, 'new.AppImage'));
  const oldImage = asAppImage(oldProgram, path.join(folder, 'old.AppImage'));
  const data = path.join(folder, 'app');
  const env = {
    MOONREEL_E2E_DATA_DIR: data,
    MOONREEL_E2E_PACK: pack,
    MOONREEL_E2E_ANILIST: clip.address,
    MOONREEL_E2E_UPDATE: here,
    MOONREEL_E2E_UPDATE_KEY: own.public,
    MOONREEL_E2E_APPIMAGE: image,
  };
  const log = () =>
    fs
      .readdirSync(data, { recursive: true })
      .filter((name) => name.includes('.log.'))
      .map((name) => fs.readFileSync(path.join(data, name), 'utf8'))
      .join('');
  const starts = () => [...log().matchAll(/Moonreel started.*?version="?([\d.]+)/g)].map(([, version]) => version);
  const offer = (version, signature, file, host = here) => {
    server.file = file;
    server.list = {
      version,
      notes: '',
      changes: { version, date: '2027-03-01', intro: ['Made up.'], sections: [] },
      platforms: { 'linux-x86_64': { signature, url: `http://${host}/app.AppImage` } },
    };
  };
  const start = async () => {
    const app = await openApp(image, env, folder);
    const [process] = running(image);
    return { ...app, process };
  };
  /** Waits for the app that the old one has started, which no driver holds. */
  const startedAgain = async (before, version) => {
    await until('the end of the old process', () => !running(image).includes(before));
    const next = await until('a new process', () => running(image)[0]);
    await until(`the start of ${version} in the log`, () => starts().at(-1) === version);
    return next;
  };
  const end = async (process_) => {
    process.kill(process_, 'SIGTERM');
    await until('the end of the app', () => running(image).length === 0);
  };

  fs.copyFileSync(oldImage, image);
  fs.chmodSync(image, 0o750);
  let app = await start();
  await app.invoke('setup_accept_notice');
  await app.invoke('setup_finish', { anicliOffered: false });

  const refusals = [
    [
      'a file signed with another key',
      'is not one the project has signed',
      () => offer('0.1.1', sign(other, newImage, '0.1.1'), newImage),
    ],
    [
      'an old genuine version under a new number',
      'is not one the project has signed',
      () => offer('0.1.1', sign(own, oldImage, '0.1.0'), oldImage),
    ],
    [
      'a file at a foreign address',
      'could not be downloaded',
      () => offer('0.1.1', sign(own, newImage, '0.1.1'), newImage, `127.0.0.2:${server.port}`),
    ],
  ];
  for (const [what, reason, prepare] of refusals) {
    console.log(what);
    prepare();
    await app.invoke('updates_check_app');
    await app.go('/settings/about');
    await app.reload();
    await app.press('Install and restart');
    await app.sees('Moonreel 0.1.1 was not installed.');
    await app.sees(reason);
    await app.picture(`refused-${refusals.findIndex(([name]) => name === what)}`);
    expect(sha256(image) === sha256(oldImage) && running(image).includes(app.process), 'the old version stays');
  }
  expect(!server.asked.some((address) => address.startsWith('127.0.0.2')), 'the foreign address was never asked');

  console.log('the new version, while a download runs');
  offer('0.1.1', sign(own, newImage, '0.1.1'), newImage);
  await app.invoke('downloads_enqueue', {
    items: [{ anilist_id: 1, episode: '1', mode: 'sub', quality: 'best', subtitles: 'embed' }],
  });
  await until('half of the clip', () => server.asked.includes(`${here}/clip.mp4`));
  await app.invoke('updates_check_app');
  await app.go('/history');
  await app.sees('Moonreel 0.1.1 is available.');
  await app.picture('offered');
  await app.press('Install and restart');
  await app.sees('1 download will stop and go on after the restart.');
  await app.picture('asked');
  await app.press('Install and restart');
  const next = await startedAgain(app.process, '0.1.1');
  await app.close();
  expect(sha256(image) === sha256(newImage), 'the file is the new version');
  expect((fs.statSync(image).mode & 0o777) === 0o750, 'it has the permissions of the old one');
  expect(starts().join() === '0.1.0,0.1.1', 'it started once');
  expect(running(image).join() === String(next), 'one process is left');
  server.isHeld = false;
  const video = await until('the downloaded file', () =>
    fs
      .readdirSync(data, { recursive: true })
      .find((name) => /\.(mp4|mkv)$/.test(name) && !name.includes('.moonreel-tmp')),
  );
  expect(video, `the download went on: ${video}`);
  await end(next);

  console.log('a damaged database with a backup');
  const database = path.join(
    data,
    fs.readdirSync(data, { recursive: true }).find((name) => name.endsWith('moonreel.db')),
  );
  fs.copyFileSync(database, `${database}.bak-1`);
  for (const more of ['-wal', '-shm']) fs.rmSync(`${database}${more}`, { force: true });
  fs.writeFileSync(database, 'not a database'.repeat(1000));
  app = await start();
  await app.press('Restore backup');
  await app.sees('Restore the backup?');
  await app.picture('restore');
  await app.press('Restore backup');
  const restored = await startedAgain(app.process, '0.1.1');
  await app.close();
  expect(starts().length === 4, 'it started again');
  expect(fs.readFileSync(database).subarray(0, 15).toString() === 'SQLite format 3', 'the database is the backup');
  await end(restored);
}

const args = process.argv.slice(2);
if (args.length !== 3) {
  console.error('usage: e2e-update.mjs <old program> <new program> <folder>, see the head of this script');
  process.exit(1);
}
const [oldProgram, newProgram, folder] = args.map((one) => path.resolve(one));
const command = [process.execPath, fileURLToPath(import.meta.url), oldProgram, newProgram, folder];
const code = runOffScreen(folder, command);
if (code === null) {
  try {
    await trial([oldProgram, newProgram, folder]);
    console.log('All of it worked.');
  } catch (error) {
    console.error(`e2e-update: ${error.message}`);
    process.exitCode = 1;
  }
  // The servers would keep it alive.
  process.exit();
}
process.exitCode = code;
