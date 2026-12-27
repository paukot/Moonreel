#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Prepares the engine manifest (engine/manifest/README.md). It never signs, never asks for a
// secret key and never pushes: those are the maintainer's.
//
//   node engine/manifest/build.mjs --check [--online]
//   node engine/manifest/build.mjs --pin <id> <ani-cli>
//   node engine/manifest/build.mjs --pin-tool <tool> <os> <arch> <file>
//   node engine/manifest/build.mjs --build (--first | --previous <engine-manifest.signed>)
//   node engine/manifest/build.mjs --join [--spare]
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import prettier from 'prettier';
import { isSignedBy, join, readKey, split } from './minisign.mjs';
import {
  bridgeAt,
  changeProblems,
  isFollowed,
  LARGEST_LIST,
  pinOf,
  SCHEMA,
  shortLivedBuilds,
  sourceProblems,
} from './rules.mjs';

const FOLDER = 'engine/manifest';
/** Ignored by Git. */
const OUT = `${FOLDER}/out`;
const SOURCE = `${FOLDER}/manifest.source.json`;
/** Kept with its signature: `--join` has to know which key made it. */
const PREVIOUS = 'previous.signed';
/**
 * No list made by hand comes near it. Going on from a thief's number would leave the spare key
 * none to count with: the app takes nothing above 2^53 - 1.
 */
const LARGEST_PLAUSIBLE_SEQUENCE = 1_000_000;
/** What a signature adds is far less. */
const ROOM_FOR_SIGNATURE = 4096;
const SCRIPT_TIMEOUT_MS = 30_000;
const TOOL_TIMEOUT_MS = 30 * 60_000;
/** As the app. */
const MOST_REDIRECTS = 10;

const readJson = (root, file) => JSON.parse(fs.readFileSync(path.join(root, file), 'utf8'));
const refuse = (problems) => {
  if (problems.length > 0) throw new Error(problems.join('\n'));
};

/**
 * Reads the source of the list and refuses it with everything that is wrong. `withOver` is for
 * CI: a build whose time is over is no reason to refuse a change that has nothing to do with it.
 */
export function check(root, { now = Date.now(), withoutCurrent, shortLived, withOver } = {}) {
  const source = readJson(root, SOURCE);
  const bundled = readJson(root, `${FOLDER}/bundled.json`);
  refuse(sourceProblems(source, { bundled, root, now, withoutCurrent, shortLived, withOver }));
  return source;
}

/** Release files are on another host than their address. Goes only where the app would. */
async function fetchTool(url, urls, get) {
  const signal = AbortSignal.timeout(TOOL_TIMEOUT_MS);
  let next = new URL(url);
  for (let redirects = 0; redirects <= MOST_REDIRECTS; redirects += 1) {
    const response = await get(next.href, { redirect: 'manual', signal });
    const location = response.headers.get('location');
    if (response.status < 300 || response.status > 399 || !location) return response;
    await response.body?.cancel();
    next = new URL(location, next);
    if (!isFollowed(next, urls)) throw new Error(`${url}: leads to ${next.origin}, where the app does not go`);
  }
  throw new Error(`${url}: more than ${MOST_REDIRECTS} redirects`);
}

async function compare({ url, urls, sha256, size, isTool }, get) {
  const response = isTool
    ? await fetchTool(url, urls, get)
    : await get(url, { redirect: 'error', signal: AbortSignal.timeout(SCRIPT_TIMEOUT_MS) });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const hash = createHash('sha256');
  let received = 0;
  for await (const bytes of response.body) {
    received += bytes.length;
    if (received > size) throw new Error(`${url}: more than the ${size} bytes of the list`);
    hash.update(bytes);
  }
  const found = hash.digest('hex');
  if (received !== size || found !== sha256) throw new Error(`${url}: ${received} bytes, SHA-256 ${found}`);
}

/** Fetches every address of the list and compares what comes with what the list says. */
export async function checkOnline({ packs, tools }, get = fetch) {
  const ofPacks = packs.flatMap(({ ani_cli, bridge }) => [ani_cli, bridge]).filter(Boolean);
  const files = [
    ...ofPacks.map((file) => ({ file, isTool: false })),
    ...Object.values(tools)
      .flat()
      .map((file) => ({ file, isTool: true })),
  ].flatMap(({ file: { urls, sha256, size }, isTool }) => urls.map((url) => ({ url, urls, sha256, size, isTool })));
  const problems = [];
  for (const file of files) {
    try {
      await compare(file, get);
    } catch (error) {
      problems.push(error.message);
    }
  }
  refuse(problems);
  return files.length;
}

/** As the format check wants it, so that only what has changed differs. */
async function writeSource(root, source) {
  const file = path.join(root, SOURCE);
  const options = { ...(await prettier.resolveConfig(file)), filepath: file };
  fs.writeFileSync(file, await prettier.format(JSON.stringify(source, null, 2), options));
}

/**
 * Writes the checksums of a pack: of the script from a file that was read before, never from a
 * download, and of the bridge from the repository.
 */
export async function pin(root, id, script) {
  const source = readJson(root, SOURCE);
  const entry = source.packs.find((pack) => pack.id === id);
  if (!entry) throw new Error(`${SOURCE} has no pack ${id}: write its entry first`);
  Object.assign(entry.ani_cli, pinOf(fs.readFileSync(script)));
  if (entry.bridge) {
    const bridge = bridgeAt(entry.bridge.urls[0]);
    if (!bridge) throw new Error(`${id}: its bridge is not in this repository`);
    Object.assign(entry.bridge, pinOf(fs.readFileSync(path.join(root, bridge.file))));
  }
  await writeSource(root, source);
  return entry;
}

/** Writes the checksum of a tool from the file whose checksum was compared with its project's. */
export async function pinTool(root, tool, os, arch, file) {
  const source = readJson(root, SOURCE);
  const entry = source.tools[tool]?.find((one) => one.os === os && one.arch === arch);
  if (!entry) throw new Error(`${SOURCE} has no ${tool} for ${os} ${arch}: write its entry first`);
  const pinned = pinOf(fs.readFileSync(file));
  const isOther = pinned.sha256 !== entry.sha256;
  Object.assign(entry, pinned);
  // That of the file before, and a wrong one fails every installation.
  if (isOther) entry.unpacked_size = null;
  await writeSource(root, source);
  return entry;
}

const keys = (root) =>
  ['current', 'spare'].map((name) => ({
    name,
    key: readKey(fs.readFileSync(path.join(root, FOLDER, 'keys', `${name}.pub`), 'utf8')),
  }));
/** `current`, `spare`, or null for a signature by neither. */
const signer = (root, signature, json) =>
  keys(root).find(({ key }) => key && isSignedBy(key, signature, json))?.name ?? null;

const showCommitted = (root) => (commit, file) =>
  execFileSync('git', ['show', `${commit}:${file}`], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });

function committedProblems(packs, show) {
  return packs
    .filter(({ bridge }) => bridge)
    .flatMap(({ id, bridge }) => {
      const { commit, file } = bridgeAt(bridge.urls[0]);
      try {
        if (pinOf(show(commit, file)).sha256 === bridge.sha256) return [];
        return [`packs[${id}].bridge: ${file} is another file at ${commit}`];
      } catch {
        return [`packs[${id}].bridge: ${file} cannot be read at ${commit}`];
      }
    });
}

/** Writes `out/manifest.json`, one step after the previous list. */
export function build(root, options) {
  const { previous: file, first, drop, unrevoke, now = Date.now(), show = showCommitted(root) } = options;
  if (Boolean(file) === Boolean(first)) throw new Error('--build needs either --previous <file> or --first');
  const source = check(root, options);

  const signed = file ? fs.readFileSync(file) : null;
  let previous = null;
  let previousBy = null;
  if (signed) {
    const { signature, json } = split(signed);
    previousBy = signer(root, signature, json);
    previous = JSON.parse(json);
    if (!(previous.sequence <= LARGEST_PLAUSIBLE_SEQUENCE)) {
      throw new Error(
        `the previous list has the sequence ${previous.sequence}, which no list made here reaches: ` +
          `see "When a key is lost or stolen" in ${FOLDER}/README.md`,
      );
    }
  }
  refuse([
    ...committedProblems(source.packs, show),
    ...(previous ? changeProblems(previous, source, { drop, unrevoke }) : []),
  ]);

  const lowest = Number(fs.readFileSync(path.join(root, FOLDER, 'min-sequence'), 'utf8'));
  const sequence = Math.max(previous?.sequence ?? 0, lowest) + 1;
  if (!Number.isSafeInteger(sequence)) throw new Error(`sequence ${sequence}: too large`);
  const manifest = {
    schema: SCHEMA,
    sequence,
    generated_at: new Date(now).toISOString().replace(/\.\d+Z$/, 'Z'),
    ...source,
  };
  const json = `${JSON.stringify(manifest, null, 2)}\n`;
  if (Buffer.byteLength(json) > LARGEST_LIST - ROOM_FOR_SIGNATURE) throw new Error('the list is larger than 1 MB');

  const out = path.join(root, OUT);
  // Also takes away a signature that belongs to an earlier list.
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out);
  fs.writeFileSync(path.join(out, 'manifest.json'), json);
  if (signed) {
    fs.writeFileSync(path.join(out, 'previous.json'), `${JSON.stringify(previous, null, 2)}\n`);
    fs.writeFileSync(path.join(out, PREVIOUS), signed);
  }
  return { sequence, previousBy };
}

function isCurrentKeyRetired(root) {
  const file = path.join(root, OUT, PREVIOUS);
  if (!fs.existsSync(file)) return false;
  const { signature, json } = split(fs.readFileSync(file));
  return signer(root, signature, json) === 'spare';
}

/** Puts the signature and the list into the one file that is published. */
export function joinSigned(root, { spare = false } = {}) {
  const out = path.join(root, OUT);
  const json = fs.readFileSync(path.join(out, 'manifest.json'));
  const signature = fs.readFileSync(path.join(out, 'manifest.json.minisig'), 'utf8');
  const by = signer(root, signature, json);
  if (!by) throw new Error(`the signature is by none of the keys in ${FOLDER}/keys, for another file, or made with -l`);
  // An app that has seen one list by the spare key never takes the current key again.
  if (by === 'current' && isCurrentKeyRetired(root)) {
    throw new Error('signed with the current key, which the previous list has retired: sign with the spare one');
  }
  if ((by === 'spare') !== spare) {
    throw new Error(
      spare
        ? 'signed with the current key, not with the spare one'
        : 'signed with the spare key, which retires the current one for good (--spare)',
    );
  }
  const signed = join(signature, json);
  if (signed.length > LARGEST_LIST) throw new Error('the list is larger than 1 MB');
  fs.writeFileSync(path.join(out, 'engine-manifest.signed'), signed);
  return { by, sequence: JSON.parse(json).sequence };
}

function warnOfShortLived(source) {
  // Shown on the run itself: nobody reads the log of a job that passes.
  const mark = process.env.GITHUB_ACTIONS ? `::warning file=${SOURCE}::` : 'WARNING: ';
  for (const { at, until, isOver } of shortLivedBuilds(source, Date.now())) {
    console.warn(
      isOver
        ? `${mark}${at}: this build is deleted about ${until}, and --build refuses it. Pin the last build of a ` +
            'month that is over, or for a security fix a newer one of this month, and publish a list'
        : `${mark}${at}: this build is deleted about ${until}. Before that, publish a list with a newer build of the ` +
            'same month (again with --short-lived), or with the last one once the month is over',
    );
  }
}

async function main(root) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      check: { type: 'boolean' },
      online: { type: 'boolean' },
      pin: { type: 'string' },
      'pin-tool': { type: 'string' },
      build: { type: 'boolean' },
      previous: { type: 'string' },
      first: { type: 'boolean' },
      drop: { type: 'string', multiple: true },
      unrevoke: { type: 'string', multiple: true },
      'without-current': { type: 'boolean' },
      'short-lived': { type: 'boolean' },
      join: { type: 'boolean' },
      spare: { type: 'boolean' },
    },
  });
  const asked = ['check', 'pin', 'pin-tool', 'build', 'join'].filter((name) => values[name]);
  const wanted = values.pin ? 1 : values['pin-tool'] ? 3 : 0;
  if (asked.length !== 1 || positionals.length !== wanted) {
    throw new Error(
      'one of --check, --pin <id> <file>, --pin-tool <tool> <os> <arch> <file>, --build and --join; see engine/manifest/README.md',
    );
  }
  const allowed = { withoutCurrent: values['without-current'], shortLived: values['short-lived'] };
  if (values.check) {
    const source = check(root, { ...allowed, withOver: allowed.shortLived });
    warnOfShortLived(source);
    console.log(`${SOURCE} agrees with bundled.json and the bridges`);
    if (values.online) console.log(`${await checkOnline(source)} addresses give the files of the list`);
  } else if (values.pin) {
    const { ani_cli: script } = await pin(root, values.pin, positionals[0]);
    console.log(`${values.pin}: ${script.size} bytes, SHA-256 ${script.sha256}`);
  } else if (values['pin-tool']) {
    const entry = await pinTool(root, values['pin-tool'], ...positionals);
    console.log(`${values['pin-tool']}: ${entry.size} bytes, SHA-256 ${entry.sha256}`);
    if (entry.archive !== 'none' && entry.unpacked_size == null) {
      console.log(`Its unpacked_size is missing: see "A new version of a tool" in ${FOLDER}/README.md`);
    }
  } else if (values.build) {
    const { sequence, previousBy } = build(root, { ...values, ...allowed });
    warnOfShortLived(readJson(root, SOURCE));
    if (values.previous) {
      if (!previousBy)
        console.warn('The previous list is signed by none of the keys here. Make sure that it is the real one.');
      console.log(`Read every difference:\n  git diff --no-index ${OUT}/previous.json ${OUT}/manifest.json`);
    }
    const isSpare = previousBy === 'spare';
    const [name, secret] = isSpare
      ? ['spare', '<other-offline>/moonreel-manifest-spare.key']
      : ['current', '<offline>/moonreel-manifest.key'];
    if (isSpare) console.log('The previous list is signed with the spare key, which has retired the current one.');
    console.log(
      `Sign, with the ${name} key on its own medium:\n  minisign -S -s ${secret} ` +
        `-x ${OUT}/manifest.json.minisig -t "moonreel engine manifest, sequence ${sequence}" -m ${OUT}/manifest.json\n` +
        `Then:\n  node ${FOLDER}/build.mjs --join${isSpare ? ' --spare' : ''}`,
    );
  } else {
    const { by, sequence } = joinSigned(root, values);
    console.log(`${OUT}/engine-manifest.signed: sequence ${sequence}, signed with the ${by} key`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    await main(path.join(path.dirname(fileURLToPath(import.meta.url)), '../..'));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
