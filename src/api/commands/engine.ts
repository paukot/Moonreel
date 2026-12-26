// SPDX-License-Identifier: GPL-3.0-or-later
import type { EngineStatus } from '../bindings/EngineStatus';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { Mode } from '../bindings/Mode';
import type { SearchOpts } from '../bindings/SearchOpts';
import type { SelfTest } from '../bindings/SelfTest';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const engineCommands = {
  engine_status: () => invoke<EngineStatus>('engine_status'),
  // A search replaced by a newer one is rejected with `engine.cancelled`, which is never shown.
  engine_search: (query: string, opts: SearchOpts) => invoke<SourceShow[]>('engine_search', { query, opts }),
  /** `refresh` skips the kept list. */
  engine_episodes: (show: WantedShow, mode: Mode, refresh?: boolean) =>
    invoke<EpisodeNumber[]>('engine_episodes', { show, mode, refresh }),
  /** Contacts the source: only on the user's click. */
  engine_self_test: () => invoke<SelfTest>('engine_self_test'),
} satisfies Partial<Record<CommandName, unknown>>;
