// SPDX-License-Identifier: GPL-3.0-or-later
// The host for `npm run dev:mock` and for component tests (docs/19-stack.md). Imported
// only dynamically by the page, so that no build carries it.
import { emit } from '@tauri-apps/api/event';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { DownloadList } from '../bindings/DownloadList';
import type { Page } from '../bindings/Page';
import type { ResultGuess } from '../bindings/ResultGuess';
import type { Settings } from '../bindings/Settings';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { matchFixture, metadataFixture } from './catalog';
import { downloadsMock } from './downloads';
import { engineMock, episodesFixture, searchFixture, type EngineScene } from './engine';
import { libraryMock } from './library';
import { backendsFixture, playerMock, type PlayerScene } from './player';
import poster from './poster.svg';
import { resetPage, settingsFixture } from './settings';
import { setupMock, type SetupScene } from './setup';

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
): void {
  let settings = settingsFixture;
  let fullscreen = false;
  const engine = engineMock(engineScene, () => settings);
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
      settings,
      engine: engine.status(),
      banner: engine.banner(),
      messages: engineScene.messages ?? [],
      setup: setup.record(),
    }),
    app_log: ({ level, message }) => {
      console.info(`app_log ${String(level)}: ${String(message)}`);
      return null;
    },
    app_close_answer: () => null,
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
    ...downloadsMock(),
    ...libraryMock(() => settings),
    ...playerMock(player),
    ...setup.commands,
    // A program that was chosen is what is found, and one that is not there cannot play.
    player_list_backends: () =>
      backendsFixture.map((one) => {
        const tool = setup.commands.setup_status().tools.find((found) => found.id === one.backend);
        if (tool && tool.place !== 'found') {
          const reason = tool.place === 'too_old' ? 'too_old' : 'not_installed';
          return { ...one, available: false, used: false, path: tool.path, version: tool.version, reason };
        }
        const chosen = settings[`players.${one.backend}_path` as keyof Settings];
        return typeof chosen === 'string' && chosen ? { ...one, path: chosen, available: true } : one;
      }),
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
  // A browser has nothing that answers the image protocol: every picture is this one, or one
  // of its own that nothing can draw.
  const internals = (window as unknown as { __TAURI_INTERNALS__: { convertFileSrc: (path: string) => string } })
    .__TAURI_INTERNALS__;
  internals.convertFileSrc = (path) => (pictures ? poster : `data:,${encodeURIComponent(path)}`);
  const all: Answers = { ...host, ...answers };
  mockIPC((command, args) => all[command]((args ?? {}) as Record<string, unknown>), { shouldMockEvents: true });
}
