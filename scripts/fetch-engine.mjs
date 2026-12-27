#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Builds the bundled engine pack in engine/bundled/, which Git ignores: upstream's script by
// commit and checksum, the bridge from this repository and a pack.json
// (docs/12-updates.md, The bundled pack). Reaches only upstream's own repository.
//
//   node scripts/fetch-engine.mjs
//   node scripts/fetch-engine.mjs --ani-cli <file>   takes that file and reaches nothing, for a
//                                                    package whose build fetches its own sources
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const TIMEOUT_MS = 30_000;

const check = (name, bytes, { sha256, size }) => {
  const found = createHash('sha256').update(bytes).digest('hex');
  if (bytes.length !== size || found !== sha256) {
    throw new Error(`${name} is not the pinned file: ${bytes.length} bytes, SHA-256 ${found}`);
  }
  return bytes;
};

const read = (file) => (fs.existsSync(file) ? fs.readFileSync(file) : null);

async function download(url, commit, get) {
  if (url !== `https://raw.githubusercontent.com/pystardust/ani-cli/${commit}/ani-cli`) {
    throw new Error(`not upstream's repository at the pinned commit: ${url}`);
  }
  const response = await get(url, { redirect: 'error', signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

/** Tries the addresses in order; the first that gives the pinned bytes wins. */
async function fetchScript(pin, get) {
  const problems = [];
  for (const url of pin.ani_cli.urls) {
    try {
      return check('ani-cli', await download(url, pin.ani_cli_commit, get), pin.ani_cli);
    } catch (error) {
      problems.push(error.message);
    }
  }
  throw new Error(`could not fetch ani-cli:\n${problems.join('\n')}`);
}

/**
 * Returns the pack's folder. A script that is already there and right is not fetched again. With
 * `file`, the script is that file or none.
 */
export async function fetchEngine(root, get = fetch, file = undefined) {
  const pin = JSON.parse(fs.readFileSync(path.join(root, 'engine/manifest/bundled.json'), 'utf8'));
  const bridge = check('the bridge', fs.readFileSync(path.join(root, pin.bridge.path)), pin.bridge);
  const bundled = path.join(root, 'engine/bundled');
  const folder = path.join(bundled, pin.id);

  let script;
  if (file === undefined) {
    script = read(path.join(folder, 'ani-cli'));
    try {
      check('ani-cli', script ?? Buffer.alloc(0), pin.ani_cli);
    } catch {
      script = await fetchScript(pin, get);
    }
  } else {
    script = check(file, fs.readFileSync(file), pin.ani_cli);
  }

  const description = {
    id: pin.id,
    ani_cli_version: pin.ani_cli_version,
    ani_cli_commit: pin.ani_cli_commit,
    ani_cli_sha256: pin.ani_cli.sha256,
    provider: pin.provider,
    bridge_protocol: pin.bridge.protocol,
    bridge_sha256: pin.bridge.sha256,
    mode_scope: pin.mode_scope,
    min_app_version: pin.min_app_version,
    origin: 'bundled',
    installed_at: new Date().toISOString(),
  };

  // Only one pack is bundled, so an older one must not stay beside it.
  for (const entry of fs.readdirSync(bundled, { withFileTypes: true })) {
    if (entry.isDirectory()) fs.rmSync(path.join(bundled, entry.name), { recursive: true });
  }
  fs.mkdirSync(folder);
  fs.writeFileSync(path.join(folder, 'ani-cli'), script);
  fs.writeFileSync(path.join(folder, 'moonreel-bridge.sh'), bridge);
  fs.writeFileSync(path.join(folder, 'pack.json'), `${JSON.stringify(description, null, 2)}\n`);
  return folder;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
  try {
    const { values } = parseArgs({ options: { 'ani-cli': { type: 'string' } } });
    const folder = await fetchEngine(root, fetch, values['ani-cli']);
    console.log(`checksums match: ${path.relative(root, folder)}`);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
