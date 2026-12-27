// SPDX-License-Identifier: GPL-3.0-or-later
import type { Bootstrap } from '../bindings/Bootstrap';
import type { CloseChoice } from '../bindings/CloseChoice';
import type { Licences } from '../bindings/Licences';
import type { LogEntry } from '../bindings/LogEntry';
import type { LogLevel } from '../bindings/LogLevel';
import type { ResetScope } from '../bindings/ResetScope';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const appCommands = {
  app_bootstrap: () => invoke<Bootstrap>('app_bootstrap'),
  app_log: (level: LogLevel, message: string) => invoke<null>('app_log', { level, message }),
  /** What the user says to the question that closing the window raised. */
  app_close_answer: (choice: CloseChoice) => invoke<null>('app_close_answer', { choice }),
  /** The window starts hidden, and the page has drawn itself. The host keeps a closed one closed. */
  app_show_window: () => invoke<null>('app_show_window'),
  /** Ends the app and what plays in it. The answer may never come. */
  app_quit: () => invoke<null>('app_quit'),
  app_set_host_strings: (map: Record<string, string>) => invoke<null>('app_set_host_strings', { map }),
  /** Clears a cache, or deletes all data, after which the app ends and may never answer. */
  app_reset: (scope: ResetScope) => invoke<null>('app_reset', { scope }),
  /** For a damaged database only. The app restarts and may never answer. */
  app_restore_backup: () => invoke<null>('app_restore_backup'),
  app_start_fresh: () => invoke<null>('app_start_fresh'),
  app_licences: () => invoke<Licences>('app_licences'),
  /** The newest entries of the log at `level` or graver, the newest first. */
  app_read_log: (level: LogLevel) => invoke<LogEntry[]>('app_read_log', { level }),
  /** Opens the folder of the log files in the file manager. */
  app_open_logs_folder: () => invoke<null>('app_open_logs_folder'),
  /** Asks where, and writes the diagnostics bundle there. False when the dialog was closed. */
  app_export_diagnostics: (removeTitles: boolean) => invoke<boolean>('app_export_diagnostics', { removeTitles }),
  /** Opens a page of AniList or MyAnimeList in the user's browser. */
  app_open_external: (url: string) => invoke<null>('app_open_external', { url }),
} satisfies Partial<Record<CommandName, unknown>>;
