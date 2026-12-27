// SPDX-License-Identifier: GPL-3.0-or-later
// The rows of the tools and what each comes to (docs/02, First-run setup). Pure: what a tool is,
// and whether something can play, is the host's answer.
import type { ManagedTool } from '../../api/bindings/ManagedTool';
import type { SetupStatus } from '../../api/bindings/SetupStatus';
import type { SetupTool } from '../../api/bindings/SetupTool';
import type { ToolStatus } from '../../api/bindings/ToolStatus';

export type RowId = 'shell' | 'player' | 'downloads' | 'protection';

export const TOOL_ROWS: readonly { id: RowId; tools: readonly SetupTool[] }[] = [
  { id: 'shell', tools: ['sh', 'sed', 'grep', 'curl'] },
  { id: 'player', tools: ['mpv', 'vlc', 'syncplay'] },
  { id: 'downloads', tools: ['yt_dlp', 'ffmpeg'] },
  { id: 'protection', tools: ['curl_impersonate'] },
];

/** The programs by their own names, which no language changes. */
export const TOOL_NAMES: Record<SetupTool, string> = {
  sh: 'sh',
  sed: 'sed',
  grep: 'grep',
  curl: 'curl',
  mpv: 'mpv',
  vlc: 'VLC',
  syncplay: 'Syncplay',
  yt_dlp: 'yt-dlp',
  ffmpeg: 'ffmpeg',
  curl_impersonate: 'curl-impersonate',
};

/** The shell and what it brings are the system's own, and nothing else can stand in. */
export const canChoose = (tool: SetupTool) => !TOOL_ROWS[0].tools.includes(tool);

const MANAGED: readonly string[] = ['yt_dlp', 'ffmpeg', 'curl_impersonate'] satisfies ManagedTool[];
export const isManaged = (tool: SetupTool): tool is SetupTool & ManagedTool => MANAGED.includes(tool);

export const toolsOf = (tools: readonly ToolStatus[], row: RowId): ToolStatus[] => {
  const wanted = TOOL_ROWS.find((one) => one.id === row)?.tools ?? [];
  return wanted.flatMap((id) => tools.find((tool) => tool.id === id) ?? []);
};

export type RowStanding = 'ready' | 'installing' | 'failed' | 'too_old' | 'missing' | 'optional' | 'off';

/** The helper is there, as Moonreel's copy or a chosen file, and its switch keeps it out of use. */
export const isSwitchedOff = (tool: ToolStatus, helperOff: boolean) =>
  helperOff && tool.id === 'curl_impersonate' && tool.place !== 'found' && (tool.managed ?? tool.user_path) !== null;

/** `hasPlayer`: whether an ordinary play would find a player, also one that is no tool here. */
export function rowStanding(
  row: RowId,
  tools: readonly ToolStatus[],
  hasPlayer: boolean,
  helperOff = false,
): RowStanding {
  if (tools.some((tool) => tool.installing)) return 'installing';
  const isReady = row === 'player' ? hasPlayer : tools.every((tool) => tool.place === 'found');
  if (isReady) return 'ready';
  if (tools.some((tool) => isSwitchedOff(tool, helperOff))) return 'off';
  if (tools.some((tool) => tool.failed)) return 'failed';
  if (row === 'protection') return 'optional';
  return tools.some((tool) => tool.place === 'too_old') ? 'too_old' : 'missing';
}

/** Something that Moonreel asks for is not there. The helper is not asked for. */
export const isAnythingMissing = (tools: readonly ToolStatus[], hasPlayer: boolean) =>
  (['shell', 'player', 'downloads'] as const).some(
    (row) => rowStanding(row, toolsOf(tools, row), hasPlayer) !== 'ready',
  );

/** What "Install missing" installs: what is needed for downloads and can be had. */
export const missingDownloads = (tools: readonly ToolStatus[]): ManagedTool[] =>
  toolsOf(tools, 'downloads').flatMap((tool) =>
    isManaged(tool.id) && tool.download && tool.place !== 'found' && !tool.installing ? [tool.id] : [],
  );

/** The command of the system installs these three. A copy that is too old is not missing to it. */
export const commandWouldHelp = (tools: readonly ToolStatus[], hasPlayer: boolean) =>
  tools.some(
    (tool) =>
      tool.place === 'missing' && (tool.id === 'mpv' ? !hasPlayer : tool.id === 'yt_dlp' || tool.id === 'ffmpeg'),
  );

/** The Flatpak of mpv is the way to a player: asked for, or what no package of this system replaces. */
export function flatpakWouldHelp(status: SetupStatus, hasPlayer: boolean, isAskedFor: boolean) {
  const mpv = status.tools.find((tool) => tool.id === 'mpv');
  if (!status.takes_flatpak || hasPlayer || !mpv || mpv.place === 'found') return false;
  return isAskedFor || status.image_based || mpv.place === 'too_old';
}
