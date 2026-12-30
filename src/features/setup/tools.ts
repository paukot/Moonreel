// SPDX-License-Identifier: GPL-3.0-or-later
// The rows of the tools and what each comes to (docs/02, First-run setup). Pure: what a tool is,
// and whether something can play, is the host's answer.
import type { SetupStatus } from '../../api/bindings/SetupStatus';
import type { SetupTool } from '../../api/bindings/SetupTool';
import type { ToolStatus } from '../../api/bindings/ToolStatus';

export type RowId = 'player' | 'thumbnails';

export const TOOL_ROWS: readonly { id: RowId; tools: readonly SetupTool[] }[] = [
  { id: 'player', tools: ['mpv', 'vlc', 'syncplay'] },
  { id: 'thumbnails', tools: ['ffmpeg'] },
];

/** The programs by their own names, which no language changes. */
export const TOOL_NAMES: Record<SetupTool, string> = {
  mpv: 'mpv',
  vlc: 'VLC',
  syncplay: 'Syncplay',
  ffmpeg: 'ffmpeg',
};

/** The host takes a file for a player only. */
export const canChoose = (tool: SetupTool) => tool !== 'ffmpeg';

export const toolsOf = (tools: readonly ToolStatus[], row: RowId): ToolStatus[] => {
  const wanted = TOOL_ROWS.find((one) => one.id === row)?.tools ?? [];
  return wanted.flatMap((id) => tools.find((tool) => tool.id === id) ?? []);
};

export type RowStanding = 'ready' | 'too_old' | 'missing';

/** `hasPlayer`: whether an ordinary play would find a player, also one that is no tool here. */
export function rowStanding(row: RowId, tools: readonly ToolStatus[], hasPlayer: boolean): RowStanding {
  const isReady = row === 'player' ? hasPlayer : tools.every((tool) => tool.place === 'found');
  if (isReady) return 'ready';
  return tools.some((tool) => tool.place === 'too_old') ? 'too_old' : 'missing';
}

/** The command of the system installs these two. A copy that is too old is not missing to it. */
export const commandWouldHelp = (tools: readonly ToolStatus[], hasPlayer: boolean) =>
  tools.some((tool) => tool.place === 'missing' && (tool.id === 'mpv' ? !hasPlayer : tool.id === 'ffmpeg'));

/** The Flatpak of mpv is the way to a player: asked for, or what no package of this system replaces. */
export function flatpakWouldHelp(status: SetupStatus, hasPlayer: boolean, isAskedFor: boolean) {
  const mpv = status.tools.find((tool) => tool.id === 'mpv');
  if (hasPlayer || !mpv || mpv.place === 'found') return false;
  return isAskedFor || status.image_based || mpv.place === 'too_old';
}
