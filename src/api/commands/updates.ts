// SPDX-License-Identifier: GPL-3.0-or-later
// The updates of Moonreel itself. Those of the engine are with the engine.
import type { AppUpdate } from '../bindings/AppUpdate';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const updatesCommands = {
  /** A build that looks for no new version answers with the state `off`. */
  updates_check_app: () => invoke<AppUpdate>('updates_check_app'),
  updates_skip_app: (version: string) => invoke<null>('updates_skip_app', { version }),
} satisfies Partial<Record<CommandName, unknown>>;
