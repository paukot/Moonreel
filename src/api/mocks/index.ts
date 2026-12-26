// SPDX-License-Identifier: GPL-3.0-or-later
// The host for `npm run dev:mock` and for component tests (docs/19-stack.md). Imported
// only dynamically by the page, so that no build carries it.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { Rematch } from '../bindings/Rematch';
import type { ResultGuess } from '../bindings/ResultGuess';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { catalogFixture, homeFixture, matchFixture, metadataFixture } from './catalog';
import { engineStatusFixture, episodesFixture, searchFixture, selfTestFixture } from './engine';
import { playerMock, type PlayerScene } from './player';
import poster from './poster.svg';
import { settingsFixture } from './settings';

export type Answers = Record<string, (args: Record<string, unknown>) => unknown>;

/**
 * Puts a host in place that keeps its settings until the page is reloaded. A test replaces
 * single answers with `answers`, such as those of a scenario.
 */
export function installMocks(answers: Answers = {}, player: PlayerScene = {}): void {
  let settings = settingsFixture;
  const host = {
    app_bootstrap: (): Bootstrap => ({ version: '0.0.0-mock', settings, engine: engineStatusFixture }),
    app_log: ({ level, message }) => {
      console.info(`app_log ${String(level)}: ${String(message)}`);
      return null;
    },
    // A browser tab is closed by its user.
    app_quit: () => null,
    app_set_host_strings: () => null,
    catalog_home: () => homeFixture,
    catalog_identify: () => 3,
    catalog_match_results: ({ results }) => matchFixture(results as SourceShow[]),
    catalog_open_result: ({ guess }): WantedShow => ({ anilist: (guess as ResultGuess).anilist_id }),
    // Another source result leaves the show what it is.
    catalog_rematch: ({ show, to }) => ('anilist' in (to as Rematch) ? to : show),
    catalog_search_metadata: () => metadataFixture,
    catalog_show: ({ show }) => catalogFixture(show as WantedShow),
    engine_episodes: () => episodesFixture,
    engine_search: () => searchFixture,
    engine_self_test: () => selfTestFixture,
    engine_status: () => engineStatusFixture,
    ...playerMock(player),
    settings_get_all: () => settings,
    // Which keys a page holds is known to the host only, so this resets all of them.
    settings_reset: () => {
      settings = settingsFixture;
      return null;
    },
    settings_set: ({ key, value }) => {
      settings = { ...settings, [String(key)]: value };
      return null;
    },
    // A browser has no window of its own to show.
    'plugin:window|show': () => null,
  } satisfies Record<CommandName | 'plugin:window|show', (args: Record<string, unknown>) => unknown>;

  mockWindows('main');
  // A browser has nothing that answers the image protocol: every picture is this one.
  const internals = (window as unknown as { __TAURI_INTERNALS__: { convertFileSrc: () => string } })
    .__TAURI_INTERNALS__;
  internals.convertFileSrc = () => poster;
  const all: Answers = { ...host, ...answers };
  mockIPC((command, args) => all[command]((args ?? {}) as Record<string, unknown>), { shouldMockEvents: true });
}
