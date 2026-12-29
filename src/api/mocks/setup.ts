// SPDX-License-Identifier: GPL-3.0-or-later
import type { CommandError } from '../bindings/CommandError';
import type { InstallKind } from '../bindings/InstallKind';
import type { SetupRecord } from '../bindings/SetupRecord';
import type { Settings } from '../bindings/Settings';
import type { SetupStatus } from '../bindings/SetupStatus';
import type { SetupTool } from '../bindings/SetupTool';
import type { SystemCommand } from '../bindings/SystemCommand';
import type { ToolStatus } from '../bindings/ToolStatus';

/** A copy of the system. */
interface SystemCopy {
  version: string | null;
  path: string;
  too_old?: true;
}

type SystemCopies = Partial<Record<SetupTool, SystemCopy>>;

export const systemCopiesFixture: SystemCopies = {
  mpv: { version: '0.42.0', path: '/usr/bin/mpv' },
  vlc: { version: '3.0.21', path: '/usr/bin/vlc' },
  ffmpeg: { version: '8.0.1', path: '/usr/bin/ffmpeg' },
};

/** Every tool of the page in its order, with its setting and the oldest version that will do. */
const TOOLS: { id: SetupTool; key?: keyof Settings; minimum?: string }[] = [
  { id: 'mpv', key: 'players.mpv_path', minimum: '0.35.0' },
  { id: 'vlc', key: 'players.vlc_path' },
  { id: 'syncplay', key: 'players.syncplay_path' },
  { id: 'ffmpeg', minimum: '5.0.0' },
];

const CHOSEN: Partial<Record<SetupTool, SystemCopy>> = {
  mpv: { version: '0.41.0', path: '/opt/tools/mpv' },
  vlc: { version: '3.0.20', path: '/opt/tools/vlc' },
  syncplay: { version: null, path: '/opt/tools/syncplay' },
};

/** An installation whose first run is long over, which most of the app is about. */
const DONE: SetupRecord = { completed: true, notice_accepted: true };

/** How the tools are when the page comes to them, and what becomes of what the page asks for. */
export interface SetupScene {
  /** What the first run has recorded. */
  record?: SetupRecord;
  kind?: InstallKind;
  /** The copies of the system. */
  system?: SystemCopies;
  /** mpv as a Flatpak. */
  flatpak?: SystemCopy;
  command?: SystemCommand | null;
  image_based?: boolean;
}

/** The tools of the host, which remember what was done as the host does. */
export function setupMock(
  scene: SetupScene,
  settings: () => Settings,
  set: (key: keyof Settings, value: string) => void,
) {
  const system = scene.system ?? systemCopiesFixture;
  let record = scene.record ?? DONE;

  const refuse = (code: string, tool: SetupTool): Promise<never> =>
    Promise.reject({ code, params: { tool }, retryable: false } satisfies CommandError);

  const statusOf = ({ id, key, minimum }: (typeof TOOLS)[number]): ToolStatus => {
    const user = (key && String(settings()[key])) || null;
    const chosen = user ? { ...CHOSEN[id], version: CHOSEN[id]?.version ?? null, path: user } : undefined;
    const copies = [
      { copy: chosen, origin: 'user' as const },
      { copy: system[id], origin: 'system' as const },
    ].filter((one): one is typeof one & { copy: SystemCopy } => one.copy !== undefined);
    const flatpak = id === 'mpv' && scene.flatpak ? { copy: scene.flatpak, origin: 'flatpak' as const } : undefined;
    const isFlatpakWanted = id === 'mpv' && settings()['players.mpv_flatpak'];
    const works = copies.find(({ copy }) => !copy.too_old);
    const used = isFlatpakWanted ? flatpak : (works ?? flatpak ?? copies[0]);
    return {
      id,
      place: used ? (used.copy.too_old ? 'too_old' : 'found') : 'missing',
      version: used?.copy.version ?? null,
      minimum: minimum ?? null,
      path: used?.copy.path ?? null,
      origin: used?.origin ?? null,
      user_path: user,
    };
  };

  const keyOf = (tool: unknown) => TOOLS.find(({ id }) => id === tool)?.key;

  return {
    record: () => record,
    commands: {
      setup_status: (): SetupStatus => ({
        install_kind: scene.kind ?? 'appimage',
        command:
          scene.command === undefined
            ? { family: 'arch', command: 'sudo pacman -S --needed mpv ffmpeg' }
            : scene.command,
        image_based: scene.image_based ?? false,
        tools: TOOLS.map(statusOf),
      }),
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
      setup_finish: () => (record = { ...record, completed: true }),
    },
  };
}
