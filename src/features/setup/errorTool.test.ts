// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { rowOfError } from './errorTool';

it.each([
  ['engine.runtime_missing', undefined, 'shell'],
  ['engine.dependency_missing', { program: 'sed' }, 'shell'],
  ['engine.dependency_missing', { program: 'yt-dlp' }, 'downloads'],
  ['engine.dependency_missing', { program: 'ffmpeg' }, 'downloads'],
  ['engine.cloudflare_blocked', undefined, 'protection'],
  ['player.no_backend', { reason: 'not_installed' }, 'player'],
  ['downloads.tool_missing', { tool: 'ffmpeg' }, 'downloads'],
  ['engine.network', undefined, undefined],
])('leads from %s %o to the row %s', (code, params, row) => {
  expect(rowOfError({ code, params })).toBe(row);
});
