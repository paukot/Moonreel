// SPDX-License-Identifier: GPL-3.0-or-later
import type { StatsOverview } from '../bindings/StatsOverview';
import type { StatsRange } from '../bindings/StatsRange';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const statsCommands = {
  /** Sums over what was watched on this computer. */
  stats_overview: (range: StatsRange) => invoke<StatsOverview>('stats_overview', { range }),
} satisfies Partial<Record<CommandName, unknown>>;
