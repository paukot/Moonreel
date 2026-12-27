// SPDX-License-Identifier: GPL-3.0-or-later
import type { EnginePacks } from '../bindings/EnginePacks';
import type { EngineStatus } from '../bindings/EngineStatus';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { Mode } from '../bindings/Mode';
import type { SearchOpts } from '../bindings/SearchOpts';
import type { SelfTest } from '../bindings/SelfTest';
import type { SourceShow } from '../bindings/SourceShow';
import type { UntestedResult } from '../bindings/UntestedResult';
import type { UntestedScript } from '../bindings/UntestedScript';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const engineCommands = {
  engine_status: () => invoke<EngineStatus>('engine_status'),
  // A search replaced by a newer one is rejected with `engine.cancelled`, which is never shown.
  engine_search: (query: string, opts: SearchOpts) => invoke<SourceShow[]>('engine_search', { query, opts }),
  /** `refresh` skips the kept list. Without `byUser` it is something Moonreel does by itself. */
  engine_episodes: (show: WantedShow, mode: Mode, options: { refresh?: boolean; byUser?: boolean } = {}) =>
    invoke<EpisodeNumber[]>('engine_episodes', { show, mode, ...options }),
  /** Contacts the source: only on the user's click. */
  engine_self_test: () => invoke<SelfTest>('engine_self_test'),
  engine_packs: () => invoke<EnginePacks>('engine_packs'),
  /** May install a new pack and contact the source to test it: only on the user's click. */
  engine_check_updates: () => invoke<EnginePacks>('engine_check_updates'),
  /** Contacts the source to test the pack: only on the user's click. */
  engine_install_pack: (id: string) => invoke<EnginePacks>('engine_install_pack', { id }),
  /** Pins the pack. Null goes back to the newest, and may then contact the source as a check does. */
  engine_use_pack: (id: string | null) => invoke<EnginePacks>('engine_use_pack', { id }),
  engine_remove_pack: (id: string) => invoke<EnginePacks>('engine_remove_pack', { id }),
  /** Fetches the newest ani-cli and only looks at it. */
  engine_fetch_untested: () => invoke<UntestedScript>('engine_fetch_untested'),
  /** Runs an unchecked script and contacts the source: only after the user has agreed to it. */
  engine_accept_untested: (sha256: string) => invoke<UntestedResult>('engine_accept_untested', { sha256 }),
  engine_discard_untested: () => invoke<null>('engine_discard_untested'),
  /** Contacts nobody. Fails with the reason when there is still no pack. */
  engine_repair: () => invoke<EngineStatus>('engine_repair'),
} satisfies Partial<Record<CommandName, unknown>>;
