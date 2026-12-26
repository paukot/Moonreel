// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogShow } from '../bindings/CatalogShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const catalogCommands = {
  /** What is known without asking the source. Rejects with `engine.result_shifted` for a local ID that is gone. */
  catalog_show: (show: WantedShow) => invoke<CatalogShow>('catalog_show', { show }),
} satisfies Partial<Record<CommandName, unknown>>;
