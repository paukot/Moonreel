#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Runs the end-to-end flows of docs/15-testing.md against the built app, on Linux, off the screen
// and without a network. Each flow has a window system, processes, ports and folders of its own,
// so several run side by side.
//
//   npm run e2e:build
//   npm run e2e [-- [--times N] [--jobs N] flow …]
//
// What a run wrote stays in target/e2e/<flow>-<number>/: the app's log, what the player was told,
// and a picture of the screen where a step failed.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { runOffScreen } from './e2e-driver.mjs';
import { FLOWS, runFlow } from './e2e-flows.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const self = fileURLToPath(import.meta.url);
const runs = path.join(root, 'target/e2e');
// Copies, made at the start: another build of this checkout puts its own program where
// `e2e:build` left the app, for instance `tauri dev` when a file changes.
const programs = {
  app: path.join(runs, 'bin/moonreel'),
  mpv: path.join(runs, 'bin/fake-mpv'),
  tool: path.join(runs, 'bin/fake-download-tool'),
};

/** Takes the built programs aside, and refuses an app that would not listen to the flows. */
function takePrograms() {
  const built = path.join(process.env.CARGO_TARGET_DIR ?? path.join(root, 'target'), 'debug');
  fs.mkdirSync(path.join(runs, 'bin'), { recursive: true });
  for (const copy of Object.values(programs)) {
    const file = path.join(built, path.basename(copy));
    if (!fs.existsSync(file)) throw new Error(`there is no ${file}. Run \`npm run e2e:build\` first.`);
    fs.copyFileSync(file, copy, fs.constants.COPYFILE_FICLONE);
  }
  // Only a build with the feature `e2e` has the name of the variable in it.
  if (!fs.readFileSync(programs.app).includes('MOONREEL_E2E_DATA_DIR')) {
    throw new Error(`${built}/moonreel is not a build for testing. Run \`npm run e2e:build\` again.`);
  }
}

/** In a window system of its own. The first call starts that system, the second runs in it. */
async function one(name, folder) {
  const code = runOffScreen(folder, [process.execPath, self, '--one', name, folder]);
  if (code !== null) {
    process.exitCode = code;
    return;
  }
  try {
    await runFlow(name, programs, folder);
  } catch (error) {
    console.error(`${name}: ${error.message}`);
    process.exitCode = 1;
  }
  // The servers would keep it alive.
  process.exit();
}

const start = (name, folder) =>
  new Promise((resolve) => {
    const from = Date.now();
    const child = spawn(process.execPath, [self, '--one', name, folder], { stdio: ['ignore', 'pipe', 'pipe'] });
    let output = '';
    for (const stream of [child.stdout, child.stderr]) stream.on('data', (part) => (output += part));
    child.on('close', (code) => resolve({ name, folder, output, passed: code === 0, ms: Date.now() - from }));
  });

async function all(names, times, jobs) {
  takePrograms();
  const queue = Array.from({ length: times }, (_, run) =>
    names.map((name) => [name, path.join(runs, `${name}-${run + 1}`)]),
  ).flat();
  const results = [];
  const from = Date.now();
  const worker = async () => {
    for (let next = queue.shift(); next; next = queue.shift()) {
      const result = await start(...next);
      results.push(result);
      const seconds = (result.ms / 1000).toFixed(1);
      console.log(`${result.passed ? 'passed' : 'FAILED'} ${result.name} in ${seconds} s`);
      if (!result.passed) console.log(`${result.output}\nSee ${result.folder}`);
    }
  };
  await Promise.all(Array.from({ length: jobs }, worker));
  const passed = results.filter((result) => result.passed).length;
  console.log(`${passed} of ${results.length} runs passed in ${((Date.now() - from) / 1000).toFixed(0)} s.`);
  if (passed < results.length) process.exitCode = 1;
}

/** A count that runs nothing would report that all of it passed. */
function count(name, value) {
  if (!/^[1-9]\d*$/.test(value)) throw new Error(`--${name} takes a whole number, not "${value}"`);
  return Number(value);
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    one: { type: 'boolean' },
    times: { type: 'string', default: '1' },
    // A flow is a window system, a web view and the app, and waits more than it works.
    jobs: { type: 'string', default: String(Math.max(1, Math.floor(os.availableParallelism() / 2))) },
  },
});

try {
  if (values.one) {
    await one(...positionals);
  } else {
    const unknown = positionals.filter((name) => !Object.hasOwn(FLOWS, name));
    if (unknown.length > 0) {
      throw new Error(`no flow "${unknown[0]}": use one of ${Object.keys(FLOWS).join(', ')}`);
    }
    const names = positionals.length > 0 ? positionals : Object.keys(FLOWS);
    await all(names, count('times', values.times), count('jobs', values.jobs));
  }
} catch (error) {
  console.error(`e2e: ${error.message}`);
  process.exitCode = 1;
}
