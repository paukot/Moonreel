#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Writes src/api/bindings/ from the Rust types that cross IPC (docs/19-stack.md, Typed IPC).
//
//   npm run gen:types     runs the export tests of ts-rs; .cargo/config.toml says where to
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));

// Emptied first, so that a type that was removed or renamed leaves no file behind.
fs.rmSync(new URL('../src/api/bindings', import.meta.url), { recursive: true, force: true });

const test = spawnSync('cargo', ['test', '--workspace', '--lib', '--locked', 'export_bindings'], {
  cwd: root,
  stdio: 'inherit',
});
if (test.error) throw test.error;
process.exitCode = test.status ?? 1;
