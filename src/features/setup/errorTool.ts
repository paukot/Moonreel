// SPDX-License-Identifier: GPL-3.0-or-later
// Which row of the Tools page an error is about, where one is (docs/10, Catalogue).
import type { CommandError } from '../../api/bindings/CommandError';
import type { RowId } from './tools';

export const TOOLS_PAGE = '/settings/tools';

const ROWS: Partial<Record<string, RowId>> = {
  'engine.runtime_missing': 'shell',
  'engine.cloudflare_blocked': 'protection',
  'player.no_backend': 'player',
  'downloads.tool_missing': 'downloads',
};

/** The programs of `engine.dependency_missing` that are tools for downloads. */
const FOR_DOWNLOADS = new Set(['yt-dlp', 'ffmpeg']);

export function rowOfError({ code, params }: Pick<CommandError, 'code' | 'params'>): RowId | undefined {
  if (code === 'engine.dependency_missing') {
    return FOR_DOWNLOADS.has(String(params?.program)) ? 'downloads' : 'shell';
  }
  return ROWS[code];
}
