// SPDX-License-Identifier: GPL-3.0-or-later
import type { Page } from '../bindings/Page';
import type { Settings } from '../bindings/Settings';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const settingsCommands = {
  settings_choose_path: (key: keyof Settings) => invoke<string | null>('settings_choose_path', { key }),
  settings_get_all: () => invoke<Settings>('settings_get_all'),
  settings_reset: (page?: Page) => invoke<null>('settings_reset', { page }),
  settings_set: <K extends keyof Settings>(key: K, value: Settings[K]) => invoke<null>('settings_set', { key, value }),
} satisfies Partial<Record<CommandName, unknown>>;
