// SPDX-License-Identifier: GPL-3.0-or-later
import type { ManagedTool } from '../bindings/ManagedTool';
import type { SetupRecord } from '../bindings/SetupRecord';
import type { SetupStatus } from '../bindings/SetupStatus';
import type { SetupTool } from '../bindings/SetupTool';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const setupCommands = {
  setup_accept_notice: () => invoke<SetupRecord>('setup_accept_notice'),
  setup_cancel: (tool: ManagedTool) => invoke<null>('setup_cancel', { tool }),
  /** The path that was chosen, or null when the user closed the dialog. */
  setup_choose_path: (tool: SetupTool) => invoke<string | null>('setup_choose_path', { tool }),
  setup_clear_path: (tool: SetupTool) => invoke<null>('setup_clear_path', { tool }),
  /** `anicliOffered`: the history of ani-cli was on a step of the setup. */
  setup_finish: (anicliOffered: boolean) => invoke<SetupRecord>('setup_finish', { anicliOffered }),
  /** Answers at once. `moonreel://setup/progress` and `setup_status` say how it goes on and ends. */
  setup_install: (tool: ManagedTool) => invoke<null>('setup_install', { tool }),
  setup_load_list: () => invoke<null>('setup_load_list'),
  setup_remove: (tool: ManagedTool) => invoke<null>('setup_remove', { tool }),
  setup_status: (refresh = false) => invoke<SetupStatus>('setup_status', { refresh }),
} satisfies Partial<Record<CommandName, unknown>>;
