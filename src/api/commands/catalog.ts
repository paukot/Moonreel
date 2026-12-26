// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const catalogCommands = {
  /**
   * What is known without asking the source. With `refresh`, AniList is asked first for what is old. Rejects with
   * `engine.result_shifted` for a local ID that is gone.
   */
  catalog_show: (show: WantedShow, refresh?: boolean) => invoke<CatalogShow>('catalog_show', { show, refresh }),
  /** The trending and season lists. With `refresh`, AniList is asked first for the old ones. */
  catalog_home: (refresh?: boolean) => invoke<CatalogHome>('catalog_home', { refresh }),
} satisfies Partial<Record<CommandName, unknown>>;
