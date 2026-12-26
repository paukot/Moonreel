// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { LocalId } from '../bindings/LocalId';
import type { MatchedResults } from '../bindings/MatchedResults';
import type { Rematch } from '../bindings/Rematch';
import type { ResultGuess } from '../bindings/ResultGuess';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { SourceShow } from '../bindings/SourceShow';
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
  /**
   * Which AniList shows the results are, in their order. Answers without AniList too, with `complete: false`: asking
   * again goes on from there. A newer call ends the wait of an older one.
   */
  catalog_match_results: (results: SourceShow[]) => invoke<MatchedResults>('catalog_match_results', { results }),
  /**
   * For a result that has both a guessed AniList ID and a local ID, before its page is shown or it is played. Answers
   * with the show to go on with: another one when the source or the user has said what the result is, and the local one
   * when the guess belongs to another result.
   */
  catalog_open_result: (result: SourceShow, guess: ResultGuess) =>
    invoke<WantedShow>('catalog_open_result', { result, guess }),
  /**
   * Learns the ID of a show that has none, by one resolve at the source. Rejects with `catalog.not_identified` when
   * the source does not tell, and with `engine.*` when it does not answer.
   */
  catalog_identify: (localId: LocalId) => invoke<AnilistId>('catalog_identify', { localId }),
  /** AniList's entries for a title. */
  catalog_search_metadata: (title: string) => invoke<ShowInfo[]>('catalog_search_metadata', { title }),
  /**
   * "Wrong show?": another AniList entry or another source result. Answers with the show to go on with. Rejects with
   * `engine.result_shifted` for another entry when nothing leads to the show any more.
   */
  catalog_rematch: (show: WantedShow, to: Rematch) => invoke<WantedShow>('catalog_rematch', { show, to }),
} satisfies Partial<Record<CommandName, unknown>>;
