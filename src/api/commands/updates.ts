// SPDX-License-Identifier: GPL-3.0-or-later
// The updates of Moonreel itself. Those of the engine are with the engine.
import type { AppUpdate } from '../bindings/AppUpdate';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const updatesCommands = {
  /** A build that looks for no new version answers with the state `off`. */
  updates_check_app: () => invoke<AppUpdate>('updates_check_app'),
  /** Restarts Moonreel at its end. Rejected with `updates.app_busy` when that would stop something and is not confirmed. */
  updates_install_app: (confirmed: boolean) => invoke<null>('updates_install_app', { confirmed }),
  /** Only while it downloads. */
  updates_cancel_app: () => invoke<null>('updates_cancel_app'),
  updates_skip_app: (version: string) => invoke<null>('updates_skip_app', { version }),
} satisfies Partial<Record<CommandName, unknown>>;
