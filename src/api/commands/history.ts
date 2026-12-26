// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { AnicliImport } from '../bindings/AnicliImport';
import type { ClearScope } from '../bindings/ClearScope';
import type { HistoryPage } from '../bindings/HistoryPage';
import type { HistoryRange } from '../bindings/HistoryRange';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const historyCommands = {
  history_record_search: (query: string) => invoke<null>('history_record_search', { query }),
  /** The newest first. */
  history_recent_searches: () => invoke<string[]>('history_recent_searches'),
  history_forget_search: (query: string) => invoke<null>('history_forget_search', { query }),
  history_clear: (scope: ClearScope) => invoke<null>('history_clear', { scope }),
  /** The sittings, the newest first. */
  history_list: (range: HistoryRange) => invoke<HistoryPage>('history_list', { range }),
  /** Takes one row out of the history. What was watched stays. */
  history_remove: (id: number) => invoke<null>('history_remove', { id }),
  /** Takes a show out of Continue watching until it is watched again. */
  history_hide_continue: (anilistId: AnilistId) => invoke<null>('history_hide_continue', { anilistId }),
  /** Takes ani-cli's history into the library, or with `preview` only says what that would do. */
  history_import_anicli: (preview: boolean) => invoke<AnicliImport>('history_import_anicli', { preview }),
} satisfies Partial<Record<CommandName, unknown>>;
