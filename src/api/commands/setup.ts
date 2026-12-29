// SPDX-License-Identifier: GPL-3.0-or-later
import type { SetupRecord } from '../bindings/SetupRecord';
import type { SetupStatus } from '../bindings/SetupStatus';
import type { SetupTool } from '../bindings/SetupTool';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const setupCommands = {
  setup_accept_notice: () => invoke<SetupRecord>('setup_accept_notice'),
  /** The path that was chosen, or null when the user closed the dialog. */
  setup_choose_path: (tool: SetupTool) => invoke<string | null>('setup_choose_path', { tool }),
  setup_clear_path: (tool: SetupTool) => invoke<null>('setup_clear_path', { tool }),
  setup_finish: () => invoke<SetupRecord>('setup_finish'),
  setup_status: (refresh = false) => invoke<SetupStatus>('setup_status', { refresh }),
} satisfies Partial<Record<CommandName, unknown>>;
