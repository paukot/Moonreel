// SPDX-License-Identifier: GPL-3.0-or-later
import type { Bootstrap } from '../bindings/Bootstrap';
import type { LogLevel } from '../bindings/LogLevel';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const appCommands = {
  app_bootstrap: () => invoke<Bootstrap>('app_bootstrap'),
  app_log: (level: LogLevel, message: string) => invoke<null>('app_log', { level, message }),
  app_set_host_strings: (map: Record<string, string>) => invoke<null>('app_set_host_strings', { map }),
} satisfies Partial<Record<CommandName, unknown>>;
