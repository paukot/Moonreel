// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { CommandError } from '../bindings/CommandError';
import type { InstallKind } from '../bindings/InstallKind';
import type { ManagedTool } from '../bindings/ManagedTool';
import type { NoDownload } from '../bindings/NoDownload';
import type { QueueSummary } from '../bindings/QueueSummary';
import type { SetupRecord } from '../bindings/SetupRecord';
import type { Settings } from '../bindings/Settings';
import type { SetupProgress } from '../bindings/SetupProgress';
import type { SetupStatus } from '../bindings/SetupStatus';
import type { SetupTool } from '../bindings/SetupTool';
import type { SystemCommand } from '../bindings/SystemCommand';
import type { ToolDownload } from '../bindings/ToolDownload';
import type { ToolList } from '../bindings/ToolList';
import type { ToolStatus } from '../bindings/ToolStatus';

/** A copy of the system. */
interface SystemCopy {
  version: string | null;
  path: string;
  too_old?: true;
}

type SystemCopies = Partial<Record<SetupTool, SystemCopy>>;

export const systemCopiesFixture: SystemCopies = {
  sh: { version: null, path: '/usr/bin/sh' },
  sed: { version: null, path: '/usr/bin/sed' },
  grep: { version: null, path: '/usr/bin/grep' },
  curl: { version: '8.17.0', path: '/usr/bin/curl' },
  mpv: { version: '0.42.0', path: '/usr/bin/mpv' },
  vlc: { version: '3.0.21', path: '/usr/bin/vlc' },
  yt_dlp: { version: '2026.12.12', path: '/usr/bin/yt-dlp' },
  ffmpeg: { version: '8.0.1', path: '/usr/bin/ffmpeg' },
};

/** What the signed list has for this system. */
const listFixture: Record<ManagedTool, ToolDownload> = {
  yt_dlp: { version: '2026.12.12', size: 41_508_826, disk: 99_352_104 },
  ffmpeg: { version: '9.1-20261130', size: 54_834_744, disk: 206_937_363 },
  curl_impersonate: { version: '2.4.2', size: 11_144_836, disk: 32_752_861 },
};

/** Every tool of the page in its order, with its setting and the oldest version that will do. */
const TOOLS: { id: SetupTool; key?: keyof Settings; minimum?: string }[] = [
  { id: 'sh' },
  { id: 'sed' },
  { id: 'grep' },
  { id: 'curl' },
  { id: 'mpv', key: 'players.mpv_path', minimum: '0.35.0' },
  { id: 'vlc', key: 'players.vlc_path' },
  { id: 'syncplay', key: 'players.syncplay_path' },
  { id: 'yt_dlp', key: 'downloads.ytdlp_path', minimum: '2024.1.1' },
  { id: 'ffmpeg', key: 'downloads.ffmpeg_path', minimum: '5.0.0' },
  { id: 'curl_impersonate', key: 'engine.curl_impersonate_path' },
];

const CHOSEN: Partial<Record<SetupTool, SystemCopy>> = {
  mpv: { version: '0.41.0', path: '/opt/tools/mpv' },
  vlc: { version: '3.0.20', path: '/opt/tools/vlc' },
  syncplay: { version: null, path: '/opt/tools/syncplay' },
  yt_dlp: { version: '2026.11.4', path: '/opt/tools/yt-dlp' },
  ffmpeg: { version: '7.1.0', path: '/opt/tools/ffmpeg' },
  curl_impersonate: { version: '8.15.0', path: '/opt/tools/curl_chrome136' },
};

/** As the codes of the host name them. */
const NAMES: Partial<Record<SetupTool, string>> = { yt_dlp: 'yt-dlp', curl_impersonate: 'curl-impersonate' };
const nameOf = (tool: SetupTool) => NAMES[tool] ?? tool;

const isManaged = (tool: SetupTool): tool is ManagedTool => tool in listFixture;

/** An installation whose first run is long over, which most of the app is about. */
const DONE: SetupRecord = { completed: true, notice_accepted: true, anicli_import_offered: true };

/** How the tools are when the page comes to them, and what becomes of what the page asks for. */
export interface SetupScene {
  /** What the first run has recorded. */
  record?: SetupRecord;
  kind?: InstallKind;
  /** The copies of the system. */
  system?: SystemCopies;
  /** mpv as a Flatpak. */
  flatpak?: SystemCopy;
  /** Moonreel's own copies, by their version. */
  own?: Partial<Record<ManagedTool, string>>;
  list?: ToolList;
  /** Why the list cannot be fetched. */
  offline?: CommandError;
  command?: SystemCommand | null;
  image_based?: boolean;
  takes_flatpak?: boolean;
  /** How every installation ends, if badly. */
  ends?: CommandError;
  /** Installations that run already and never end. */
  installing?: SetupProgress[];
}

/** As `downloads_estimate` says it: a command only where there is no ffmpeg at all. */
export function missingDownloadTool({ tools, command }: SetupStatus): CommandError | null {
  const ffmpeg = tools.find((tool) => tool.id === 'ffmpeg');
  if (!ffmpeg || ffmpeg.place === 'found') return null;
  const params: Record<string, string> = { tool: 'ffmpeg' };
  if (ffmpeg.place === 'too_old') Object.assign(params, { reason: 'too_old', needed: ffmpeg.minimum ?? '' });
  else if (command) Object.assign(params, command);
  return { code: 'downloads.tool_missing', params, retryable: false };
}

/** The tools of the host, which remember what was done as the host does. */
export function setupMock(
  scene: SetupScene,
  settings: () => Settings,
  set: (key: keyof Settings, value: string) => void,
  queue: () => QueueSummary,
) {
  const system = scene.system ?? systemCopiesFixture;
  let own = scene.own ?? {};
  let list: ToolList = scene.list ?? { state: 'ready' };
  let record = scene.record ?? DONE;
  const running = new Map((scene.installing ?? []).map((progress) => [progress.tool, progress]));
  const failed = new Map<ManagedTool, CommandError>();

  const refuse = (code: string, tool: SetupTool): Promise<never> =>
    Promise.reject({ code, params: { tool: nameOf(tool) }, retryable: false } satisfies CommandError);
  const tell = (progress: SetupProgress) => void emit('moonreel://setup/progress', progress);

  const whyNot = (id: SetupTool): NoDownload | null => {
    if (!isManaged(id)) return id === 'mpv' ? 'package_manager' : 'not_offered';
    if (list.state === 'ready') return null;
    return list.state === 'untrusted' ? 'untrusted' : 'no_list';
  };

  const statusOf = ({ id, key, minimum }: (typeof TOOLS)[number]): ToolStatus => {
    const version = isManaged(id) ? own[id] : undefined;
    const isOff = id === 'curl_impersonate' && settings()['engine.use_curl_impersonate'] === 'off';
    const user = (key && String(settings()[key])) || null;
    const chosen = user ? { ...CHOSEN[id], version: CHOSEN[id]?.version ?? null, path: user } : undefined;
    const managed = version ? { version, path: `/home/user/.local/share/moonreel/tools/${nameOf(id)}` } : undefined;
    const copies = [
      { copy: isOff ? undefined : chosen, origin: 'user' as const },
      { copy: system[id], origin: 'system' as const },
      { copy: isOff ? undefined : managed, origin: 'managed' as const },
    ].filter((one): one is typeof one & { copy: SystemCopy } => one.copy !== undefined);
    const flatpak = id === 'mpv' && scene.flatpak ? { copy: scene.flatpak, origin: 'flatpak' as const } : undefined;
    const isFlatpakWanted = id === 'mpv' && settings()['players.mpv_flatpak'];
    const works = copies.find(({ copy }) => !copy.too_old);
    const used = isFlatpakWanted ? flatpak : (works ?? flatpak ?? copies[0]);
    const reason = whyNot(id);
    const download = isManaged(id) && !reason ? listFixture[id] : null;
    return {
      id,
      place: used ? (used.copy.too_old ? 'too_old' : 'found') : 'missing',
      version: used?.copy.version ?? null,
      minimum: minimum ?? null,
      path: used?.copy.path ?? null,
      origin: used?.origin ?? null,
      user_path: user,
      managed: version ? { version } : null,
      download,
      no_download: reason,
      update: Boolean(version && download && download.version !== version),
      installing: (isManaged(id) && running.get(id)) || null,
      failed: (isManaged(id) && failed.get(id)) || null,
    };
  };

  /** As the host tells it, with nothing between the steps. */
  const install = (tool: ManagedTool) => {
    const total = listFixture[tool].size;
    const step = (phase: SetupProgress['phase'], received = 0, error: CommandError | null = null): SetupProgress => ({
      tool,
      phase,
      received,
      total: phase === 'preparing' ? 0 : total,
      error,
    });
    running.set(tool, step('preparing'));
    failed.delete(tool);
    tell(step('preparing'));
    // The answer comes first: the host only begins.
    queueMicrotask(() => {
      // It was cancelled meanwhile.
      if (!running.has(tool)) return;
      const error =
        list.state === 'ready'
          ? scene.ends
          : scene.offline && ({ code: 'setup.list_unavailable', retryable: true } satisfies CommandError);
      running.delete(tool);
      if (error) {
        failed.set(tool, error);
        tell(step('failed', 0, error));
        return;
      }
      list = { state: 'ready' };
      own = { ...own, [tool]: listFixture[tool].version };
      tell(step('downloading', total / 2));
      tell(step('unpacking', total));
      tell(step('testing', total));
      tell(step('done', total));
    });
  };

  const keyOf = (tool: unknown) => TOOLS.find(({ id }) => id === tool)?.key;

  return {
    record: () => record,
    commands: {
      setup_status: (): SetupStatus => ({
        install_kind: scene.kind ?? 'appimage',
        list,
        command:
          scene.command === undefined
            ? { family: 'arch', command: 'sudo pacman -S --needed mpv yt-dlp ffmpeg' }
            : scene.command,
        image_based: scene.image_based ?? false,
        takes_flatpak: scene.takes_flatpak ?? true,
        tools: TOOLS.map(statusOf),
      }),
      setup_load_list: () => {
        if (list.state === 'untrusted') {
          return Promise.reject({ code: 'updates.manifest_unreachable', retryable: true } satisfies CommandError);
        }
        if (scene.offline) {
          // One that is there already stays.
          if (list.state !== 'ready') list = { state: 'unavailable', error: scene.offline };
          return Promise.reject(scene.offline);
        }
        list = { state: 'ready' };
        return null;
      },
      setup_install: ({ tool }: Record<string, unknown>) => {
        const wanted = tool as ManagedTool;
        if (list.state === 'untrusted') return refuse('setup.no_list', wanted);
        if (!running.has(wanted)) install(wanted);
        return null;
      },
      setup_cancel: ({ tool }: Record<string, unknown>) => {
        const progress = running.get(tool as ManagedTool);
        if (progress) {
          running.delete(progress.tool);
          tell({ ...progress, phase: 'cancelled' });
        }
        return null;
      },
      setup_remove: ({ tool }: Record<string, unknown>) => {
        const gone = tool as ManagedTool;
        const { active, waiting, paused } = queue();
        if (gone !== 'curl_impersonate' && (active > 0 || (waiting > 0 && !paused)))
          return refuse('setup.in_use', gone);
        own = { ...own, [gone]: undefined };
        failed.delete(gone);
        return null;
      },
      setup_choose_path: ({ tool }: Record<string, unknown>) => {
        const key = keyOf(tool);
        const chosen = CHOSEN[tool as SetupTool];
        if (!key || !chosen) return refuse('setup.path_invalid', tool as SetupTool);
        set(key, chosen.path);
        return chosen.path;
      },
      setup_clear_path: ({ tool }: Record<string, unknown>) => {
        const key = keyOf(tool);
        if (!key) return refuse('setup.path_invalid', tool as SetupTool);
        set(key, '');
        return null;
      },
      setup_accept_notice: () => (record = { ...record, notice_accepted: true }),
      setup_finish: ({ anicliOffered }: Record<string, unknown>) =>
        (record = {
          ...record,
          completed: true,
          anicli_import_offered: record.anicli_import_offered || anicliOffered === true,
        }),
    },
  };
}
