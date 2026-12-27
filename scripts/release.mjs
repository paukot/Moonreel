#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// The steps of a release that need no judgement (docs/12-updates.md, Releasing the app). By hand:
//
//   node scripts/release.mjs prepare <version>   writes the version into its files, on `dev`
//   node scripts/release.mjs check               what has to be true before the tag
//   node scripts/release.mjs aur <version>       the checksums for the AUR, of the published files
//
// By .github/workflows/release.yml:
//
//   node scripts/release.mjs check <tag>         the same, and that the tag is right and on `main`
//   node scripts/release.mjs verify <folder>     the files of the release and the signature
//   node scripts/release.mjs feed <folder>       the same, and writes latest.json there
//   node scripts/release.mjs notes               prints the text for the page of the release
//   node scripts/release.mjs channel <file>      makes this latest.json the beta channel's list,
//                                                unless that one has a version as new
//
// It never commits, tags, pushes, signs or publishes. `channel` writes one file on a branch.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readKey } from '../engine/manifest/minisign.mjs';
import {
  changesOf,
  checkFeed,
  checkSignature,
  isNewer,
  makeFeed,
  plainNotes,
  releaseFiles,
  updaterKey,
  versionNumbers,
} from './release-feed.mjs';

const PKGBUILDS = ['packaging/aur/moonreel/PKGBUILD', 'packaging/aur/moonreel-bin/PKGBUILD'];
const CHANNELS = 'release-channels';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const reader = (root) => (file) => fs.readFileSync(path.join(root, file), 'utf8');

/** What stands once for the whole workspace, such as its version. */
function ofWorkspace(root, name) {
  const [, table] = reader(root)('Cargo.toml').split(/^\[workspace\.package\]$/m);
  const value = new RegExp(`^${name} = "(.*)"$`, 'm').exec(table?.split(/^\[/m)[0] ?? '')?.[1];
  if (!value) throw new Error(`Cargo.toml has no ${name} in [workspace.package]`);
  return value;
}

const updaterKeyOf = (root) => updaterKey(JSON.parse(reader(root)('src-tauri/tauri.conf.json')).plugins.updater.pubkey);

/** Everything that is wrong, so that one run is enough. */
export function check(root, tag, git = gitOf(root)) {
  const read = reader(root);
  const version = ofWorkspace(root, 'version');
  const problems = [];
  const attempt = (what) => {
    try {
      what();
    } catch (error) {
      problems.push(error.message);
    }
  };
  const need = (right, problem) => {
    if (!right) problems.push(problem);
  };

  attempt(() => versionNumbers(version));
  attempt(() => changesOf(read('CHANGELOG.md'), version));
  attempt(() => updaterKeyOf(root));
  for (const name of ['current', 'spare']) {
    attempt(() => need(readKey(read(`engine/manifest/keys/${name}.pub`)), `the ${name} manifest key is a placeholder`));
  }
  need(
    /^[1-9]\d*\s*$/.test(read('engine/manifest/min-sequence')),
    'engine/manifest/min-sequence is not the sequence of a published engine list',
  );
  for (const file of PKGBUILDS) {
    need(read(file).includes(`\npkgver=${version}\n`), `${file} is not of version ${version}`);
  }
  if (tag !== undefined) {
    need(tag === `v${version}`, `the tag ${tag} is not v${version}, the version in Cargo.toml`);
    attempt(() => {
      try {
        git('merge-base', '--is-ancestor', 'HEAD', 'refs/remotes/origin/main');
      } catch {
        throw new Error('the commit is not on main');
      }
    });
  }
  if (problems.length > 0) throw new Error(problems.join('\n'));
  return version;
}

const gitOf =
  (root) =>
  (...args) =>
    execFileSync('git', ['-C', root, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();

const updateLock = (root) =>
  execFileSync('cargo', ['update', '--workspace', '--offline', '--quiet'], { cwd: root, stdio: 'inherit' });

export function prepare(root, version, { git = gitOf(root), lock = updateLock } = {}) {
  const read = reader(root);
  const before = ofWorkspace(root, 'version');
  versionNumbers(version);
  if (isNewer(before, version)) throw new Error(`${version} is older than ${before}`);
  if (git('branch', '--show-current') !== 'dev') throw new Error('a version is prepared on `dev`');
  if (git('status', '--porcelain') !== '') throw new Error('there are changes that are not committed');
  changesOf(read('CHANGELOG.md'), version);
  if (version === before) return false;

  const replace = (file, pattern, by) => fs.writeFileSync(path.join(root, file), read(file).replace(pattern, by));
  replace(
    'Cargo.toml',
    /(^\[workspace\.package\]\n(?:[^[\n].*\n)*?version = ").*(")/m,
    (_, start, end) => `${start}${version}${end}`,
  );
  if (ofWorkspace(root, 'version') !== version) throw new Error('the version in Cargo.toml was not found');
  for (const file of PKGBUILDS) {
    replace(file, /^pkgver=.*$/m, `pkgver=${version}`);
    replace(file, /^pkgrel=.*$/m, 'pkgrel=1');
  }
  lock(root);
  return true;
}

/** Refuses a folder that is not just the release, or whose files are not the ones that were built. */
export function verify(root, folder) {
  const version = ofWorkspace(root, 'version');
  const files = releaseFiles(version);
  const signatureFile = `${files.appimage}.sig`;
  const there = fs.readdirSync(folder).sort();
  const wanted = [...Object.values(files), signatureFile].sort();
  if (there.join('\n') !== wanted.join('\n')) {
    throw new Error(`the files of the release are\n  ${wanted.join('\n  ')}\nand not\n  ${there.join('\n  ')}`);
  }
  const bytes = (name) => fs.readFileSync(path.join(folder, name));
  const packages = [files.appimage, files.deb, files.rpm];
  const sums = packages.map((name) => `${sha256(bytes(name))}  ${name}`).sort();
  if (bytes(files.sums).toString().trim().split('\n').sort().join('\n') !== sums.join('\n')) {
    throw new Error('SHA256SUMS is not of these packages');
  }
  const signature = bytes(signatureFile).toString().trim();
  checkSignature({ key: updaterKeyOf(root), signature, bytes: bytes(files.appimage), version });
  return { version, signature };
}

export function feed(root, folder, now = new Date()) {
  const { version, signature } = verify(root, folder);
  const list = makeFeed({
    version,
    repository: ofWorkspace(root, 'repository'),
    changes: changesOf(reader(root)('CHANGELOG.md'), version),
    signature,
    now,
  });
  fs.writeFileSync(path.join(folder, 'latest.json'), `${JSON.stringify(list, null, 2)}\n`);
}

/** `root` is the tree of the release. Answers what it did. Another run at the same time makes GitHub refuse the write. */
export async function moveChannel(root, file, { api, token, get = fetch }) {
  const repository = ofWorkspace(root, 'repository');
  const text = fs.readFileSync(file, 'utf8');
  const list = JSON.parse(text);
  checkFeed(list, { version: ofWorkspace(root, 'version'), repository });

  const place = `${api}/repos/${new URL(repository).pathname.slice(1)}/contents/beta.json`;
  const headers = { accept: 'application/vnd.github+json', authorization: `Bearer ${token}` };
  const found = await get(`${place}?ref=${CHANNELS}`, { headers });
  // GitHub answers the same for a branch that is not there, and then refuses the write.
  if (!found.ok && found.status !== 404) throw new Error(`reading beta.json: HTTP ${found.status}`);
  const before = found.ok ? await found.json() : undefined;
  if (before) {
    const { version } = JSON.parse(Buffer.from(before.content, 'base64').toString());
    if (!isNewer(list.version, version)) return `beta.json stays at ${version}`;
  }
  const written = await get(place, {
    method: 'PUT',
    headers,
    body: JSON.stringify({
      message: `Offer ${list.version}`,
      branch: CHANNELS,
      content: Buffer.from(text).toString('base64'),
      ...(before && { sha: before.sha }),
    }),
  });
  if (!written.ok) throw new Error(`writing beta.json: HTTP ${written.status}`);
  return `beta.json is now at ${list.version}`;
}

/** What the maintainer enters into the PKGBUILDs, for which the files have to be published. */
export async function aurChecksums(root, version, get = fetch) {
  versionNumbers(version);
  const repository = ofWorkspace(root, 'repository');
  const sumOf = async (address) => {
    const response = await get(address);
    if (!response.ok) throw new Error(`${address}: HTTP ${response.status}`);
    return sha256(Buffer.from(await response.arrayBuffer()));
  };
  return {
    source: await sumOf(`${repository}/archive/refs/tags/v${version}.tar.gz`),
    deb: await sumOf(`${repository}/releases/download/v${version}/${releaseFiles(version).deb}`),
  };
}

async function main([command, argument, ...more]) {
  const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
  const given = () => {
    if (argument === undefined) throw new Error(`${command} needs an argument, see the head of this script`);
    return argument;
  };
  if (more.length > 0) throw new Error(`too many arguments: ${more.join(' ')}`);
  switch (command) {
    case 'prepare':
      console.log(
        prepare(root, given())
          ? `Version ${argument} is written. Read \`git diff\`, commit it, and go on as in docs/12-updates.md.`
          : `The files are of version ${argument} already. Go on as in docs/12-updates.md.`,
      );
      break;
    case 'check':
      console.log(`Version ${check(root, argument)} can be released.`);
      break;
    case 'verify':
      console.log(`The files of version ${verify(root, given()).version} are right.`);
      break;
    case 'feed':
      feed(root, given());
      break;
    case 'notes':
      console.log(plainNotes(changesOf(reader(root)('CHANGELOG.md'), ofWorkspace(root, 'version'))));
      break;
    case 'channel': {
      const { GITHUB_API_URL: api, GITHUB_TOKEN: token } = process.env;
      if (!api || !token) throw new Error('GITHUB_API_URL and GITHUB_TOKEN are not set');
      console.log(await moveChannel(root, given(), { api, token }));
      break;
    }
    case 'aur': {
      const { source, deb } = await aurChecksums(root, given());
      console.log(`moonreel      pkgver=${argument}  first of sha256sums: '${source}'`);
      console.log(`moonreel-bin  pkgver=${argument}  sha256sums: '${deb}'`);
      break;
    }
    default:
      throw new Error('usage: release.mjs prepare|check|aur|verify|feed|notes|channel, see the head of this script');
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(`release: ${error.message}`);
    process.exitCode = 1;
  });
}
