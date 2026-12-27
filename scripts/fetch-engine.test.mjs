// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fetchEngine } from './fetch-engine.mjs';

const COMMIT = 'a'.repeat(40);
const URL = `https://raw.githubusercontent.com/pystardust/ani-cli/${COMMIT}/ani-cli`;
const SCRIPT = '#!/bin/sh\n# made-up script\n';
const BRIDGE = '#!/bin/sh\n# made-up bridge\n';

const pinned = (text) => ({ sha256: createHash('sha256').update(text).digest('hex'), size: text.length });

let root;
let asked;

const get =
  (body, status = 200) =>
  async (url) => {
    asked.push(url);
    return new Response(body, { status });
  };
const writePin = (change = {}) => {
  const pin = {
    id: '1.0-made-up-1',
    ani_cli_version: '1.0',
    ani_cli_commit: COMMIT,
    provider: 'made-up',
    mode_scope: 'links',
    ani_cli: { urls: [URL], ...pinned(SCRIPT) },
    bridge: { protocol: 1, path: 'bridge.sh', ...pinned(BRIDGE) },
    min_app_version: '0.1.0',
    ...change,
  };
  fs.writeFileSync(path.join(root, 'engine/manifest/bundled.json'), JSON.stringify(pin));
};
const packs = () => fs.readdirSync(path.join(root, 'engine/bundled')).toSorted();

beforeEach(() => {
  asked = [];
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'fetch-engine-test-'));
  fs.mkdirSync(path.join(root, 'engine/manifest'), { recursive: true });
  fs.mkdirSync(path.join(root, 'engine/bundled'));
  fs.writeFileSync(path.join(root, 'engine/bundled/.gitkeep'), '');
  fs.writeFileSync(path.join(root, 'bridge.sh'), BRIDGE);
  writePin();
});
afterEach(() => {
  fs.rmSync(root, { recursive: true, force: true });
});

describe('fetchEngine', () => {
  it('writes the script, the bridge and a pack.json with their checksums', async () => {
    const folder = await fetchEngine(root, get(SCRIPT));

    expect(asked).toEqual([URL]);
    expect(fs.readFileSync(path.join(folder, 'ani-cli'), 'utf8')).toBe(SCRIPT);
    expect(fs.readFileSync(path.join(folder, 'moonreel-bridge.sh'), 'utf8')).toBe(BRIDGE);
    expect(JSON.parse(fs.readFileSync(path.join(folder, 'pack.json'), 'utf8'))).toMatchObject({
      id: '1.0-made-up-1',
      ani_cli_sha256: pinned(SCRIPT).sha256,
      bridge_sha256: pinned(BRIDGE).sha256,
      bridge_protocol: 1,
      mode_scope: 'links',
      origin: 'bundled',
    });
  });

  it('writes nothing when the bytes are not the pinned ones', async () => {
    await expect(fetchEngine(root, get(`${SCRIPT}# more\n`))).rejects.toThrow(/not the pinned file/);
    await expect(fetchEngine(root, get('gone', 404))).rejects.toThrow(/HTTP 404/);
    expect(packs()).toEqual(['.gitkeep']);
  });

  it('refuses any other address before asking it', async () => {
    writePin({ ani_cli: { urls: ['https://example.invalid/ani-cli'], ...pinned(SCRIPT) } });
    await expect(fetchEngine(root, get(SCRIPT))).rejects.toThrow(/not upstream/);
    expect(asked).toEqual([]);
  });

  it('refuses a bridge that is not the pinned one', async () => {
    fs.appendFileSync(path.join(root, 'bridge.sh'), '# changed\n');
    await expect(fetchEngine(root, get(SCRIPT))).rejects.toThrow(/the bridge is not the pinned file/);
  });

  it('takes the script from a given file and asks nobody', async () => {
    const file = path.join(root, 'ani-cli-of-the-package');
    fs.writeFileSync(file, SCRIPT);

    const folder = await fetchEngine(root, get(SCRIPT), file);

    expect(asked).toEqual([]);
    expect(fs.readFileSync(path.join(folder, 'ani-cli'), 'utf8')).toBe(SCRIPT);
  });

  it('fails for a given file that is wrong or missing, and downloads nothing', async () => {
    const file = path.join(root, 'ani-cli-of-the-package');
    await expect(fetchEngine(root, get(SCRIPT), file)).rejects.toThrow(/no such file/);
    fs.writeFileSync(file, `${SCRIPT}# more\n`);
    await expect(fetchEngine(root, get(SCRIPT), file)).rejects.toThrow(/not the pinned file/);
    expect(asked).toEqual([]);
    expect(packs()).toEqual(['.gitkeep']);
  });

  it('fetches a good script only once, and removes the pack of an older pin', async () => {
    await fetchEngine(root, get(SCRIPT));
    writePin({ id: '1.0-made-up-2' });
    await fetchEngine(root, get(SCRIPT));
    await fetchEngine(root, get(SCRIPT));

    expect(asked).toHaveLength(2);
    expect(packs()).toEqual(['.gitkeep', '1.0-made-up-2']);
  });
});
