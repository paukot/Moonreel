// SPDX-License-Identifier: GPL-3.0-or-later
// One wrapper per command of the host, under the command's own name, written by hand.
import type { CommandName } from '../commands.generated';
import { appCommands } from './app';
import { catalogCommands } from './catalog';
import { downloadsCommands } from './downloads';
import { engineCommands } from './engine';
import { historyCommands } from './history';
import { libraryCommands } from './library';
import { playerCommands } from './player';
import { settingsCommands } from './settings';
import { setupCommands } from './setup';
import { updatesCommands } from './updates';

// Fails the type check when a command has no wrapper. A wrapper without a command fails in
// its own file, which may hold command names only.
export const commands = {
  ...appCommands,
  ...catalogCommands,
  ...downloadsCommands,
  ...engineCommands,
  ...historyCommands,
  ...libraryCommands,
  ...playerCommands,
  ...settingsCommands,
  ...setupCommands,
  ...updatesCommands,
} satisfies Record<CommandName, unknown>;
