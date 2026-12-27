// SPDX-License-Identifier: GPL-3.0-or-later
// The host for `npm run dev:mock` and for component tests (docs/19-stack.md). Imported
// only dynamically by the page, so that no build carries it.
import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import type { BackendInfo } from '../bindings/BackendInfo';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { DownloadEstimate } from '../bindings/DownloadEstimate';
import type { DownloadList } from '../bindings/DownloadList';
import type { Page } from '../bindings/Page';
import type { ResultGuess } from '../bindings/ResultGuess';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { matchFixture, metadataFixture } from './catalog';
import { downloadsMock } from './downloads';
import { engineMock, episodesFixture, searchFixture, type EngineScene } from './engine';
import { libraryMock } from './library';
import { backendsFixture, playerMock, type PlayerScene } from './player';
import banner from './banner.svg';
import poster from './poster.svg';
import { licencesFixture, logFixture, resetPage, settingsFixture } from './settings';
import type { StorageScene } from './scenarios';
import { missingDownloadTool, setupMock, type SetupScene } from './setup';
import { updatesMock, type AppUpdateScene } from './updates';

/** The commands of the window that src/api/window.ts uses. */
type WindowCommand = `plugin:window|${'is_fullscreen' | 'set_fullscreen'}`;

export type Answers = Record<string, (args: Record<string, unknown>) => unknown>;

/**
 * Puts a host in place that keeps its settings until the page is reloaded. A test replaces
 * single answers with `answers`, such as those of a scenario.
 */
export function installMocks(
  answers: Answers = {},
  player: PlayerScene = {},
  /** False for pictures that do not load. */
  pictures = true,
  engineScene: EngineScene = {},
  setupScene: SetupScene = {},
  storageScene: StorageScene = {},
  updateScene: AppUpdateScene = {},
): void {
  let settings = settingsFixture;
  let fullscreen = false;
  const engine = engineMock(engineScene, () => settings);
  const queue = downloadsMock();
  const updates = updatesMock(updateScene);
  const setup = setupMock(
    setupScene,
    () => settings,
    (key, value) => {
      settings = { ...settings, [key]: value };
    },
    // Also that of a scenario.
    () => (all.downloads_list({}) as DownloadList).queue,
  );
  const host = {
    app_bootstrap: (): Bootstrap => ({
      version: '0.0.0-mock',
      install_kind: 'appimage',
      repository: 'https://github.com/paukot/Moonreel',
      published: false,
      settings,
      engine: engine.status(),
      banner: engine.banner(),
      messages: engineScene.messages ?? [],
      app_update: updates.update(),
      setup: setup.record(),
      ...storageScene,
    }),
    app_log: ({ level, message }) => {
      console.info(`app_log ${String(level)}: ${String(message)}`);
      return null;
    },
    app_close_answer: () => null,
    // There is no dialog here: as if a place had been chosen.
    app_export_diagnostics: () => true,
    app_licences: () => licencesFixture,
    app_read_log: ({ level }) => {
      const graveness = ['error', 'warn', 'info', 'debug'];
      return logFixture.filter((entry) => graveness.indexOf(entry.level) <= graveness.indexOf(String(level)));
    },
    app_open_logs_folder: () => null,
    // A browser tab cannot end with its data: nothing is seen to happen.
    app_reset: () => null,
    app_restore_backup: () => null,
    app_start_fresh: () => null,
    app_show_window: () => null,
    // A browser tab is closed by its user.
    app_quit: () => null,
    app_set_host_strings: () => null,
    catalog_check_connection: () => {
      void emit('moonreel://app/connection', { service: 'anilist', online: true });
      return null;
    },
    catalog_identify: () => 5,
    catalog_match_results: ({ results }) => matchFixture(results as SourceShow[]),
    catalog_open_result: ({ guess }): WantedShow => ({ anilist: (guess as ResultGuess).anilist_id }),
    catalog_search_metadata: () => metadataFixture,
    engine_search: () => searchFixture,
    engine_episodes: ({ show }) =>
      // The one that is still to air has none.
      (show as { anilist?: number }).anilist === 3
        ? Promise.reject({ code: 'engine.no_episodes', retryable: false })
        : episodesFixture,
    ...engine.answers,
    ...queue,
    ...libraryMock(() => settings),
    ...playerMock(player),
    ...setup.commands,
    ...updates.commands,
    // What is missing is told by the tools as they are. A scenario of the queue names its own.
    downloads_estimate: (args: Record<string, unknown>): DownloadEstimate => ({
      ...queue.downloads_estimate(args),
      tools_missing: missingDownloadTool(setup.commands.setup_status()),
    }),
    // A player is what the tools found of it, and a command of the user's own is one more. As the
    // host picks it, a play uses the default one, and else the first that Moonreel plays with itself.
    player_list_backends: (): BackendInfo[] => {
      const { tools } = setup.commands.setup_status();
      const listed = backendsFixture.map((one): BackendInfo => {
        const tool = tools.find((found) => found.id === one.backend);
        if (!tool) return one;
        const available = tool.place === 'found';
        const reason = available ? null : tool.place === 'too_old' ? 'too_old' : 'not_installed';
        return { ...one, available, reason, path: tool.path, version: tool.version };
      });
      const [program] = settings['players.custom_command'];
      if (program) {
        const own = { backend: 'custom', path: program, version: null, reason: null } as const;
        listed.push({ ...own, available: true, control: false, used: false });
      }
      const order = [settings['playback.default_backend'], 'embedded', 'mpv', 'iina', 'vlc'];
      const used = order.map((id) => listed.find((one) => one.backend === id && one.available)).find(Boolean);
      return listed.map((one) => ({ ...one, used: one === used }));
    },
    settings_get_all: () => settings,
    settings_choose_path: ({ key }) => {
      const chosen = String(key).startsWith('downloads.')
        ? '/mnt/videos'
        : `/opt/players/${String(key).replace(/^players\.|_path$/g, '')}`;
      settings = { ...settings, [String(key)]: chosen };
      return chosen;
    },
    settings_reset: ({ page }) => {
      settings = resetPage(settings, page as Page | undefined);
      return null;
    },
    settings_set: ({ key, value }) => {
      if (key === 'updates.channel' && value !== settings['updates.channel']) updates.channelChanged();
      settings = { ...settings, [String(key)]: value };
      return null;
    },
    // A browser has no window of its own to show, or to make fill the screen.
    'plugin:window|is_fullscreen': () => fullscreen,
    'plugin:window|set_fullscreen': ({ value }) => {
      fullscreen = value === true;
      return null;
    },
  } satisfies Record<CommandName | WindowCommand, (args: Record<string, unknown>) => unknown>;

  mockWindows('main');
  // A browser has nothing that answers the image protocol: every poster is this one and every wide
  // picture that one, or one of its own that nothing can draw.
  const internals = (window as unknown as { __TAURI_INTERNALS__: { convertFileSrc: (path: string) => string } })
    .__TAURI_INTERNALS__;
  internals.convertFileSrc = (path) =>
    pictures ? (path.startsWith('banner/') ? banner : poster) : `data:,${encodeURIComponent(path)}`;
  const all: Answers = { ...host, ...answers };
  mockIPC((command, args) => all[command]((args ?? {}) as Record<string, unknown>), { shouldMockEvents: true });
}
