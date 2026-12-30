// SPDX-License-Identifier: GPL-3.0-or-later
// One wrapper per command of the host, under the command's own name, written by hand.
import type { CommandName } from '../commands.generated';
import { appCommands } from './app';
import { catalogCommands } from './catalog';
import { historyCommands } from './history';
import { libraryCommands } from './library';
import { localLibraryCommands } from './localLibrary';
import { notificationsCommands } from './notifications';
import { playerCommands } from './player';
import { settingsCommands } from './settings';
import { setupCommands } from './setup';
import { statsCommands } from './stats';
import { trackersCommands } from './trackers';
import { updatesCommands } from './updates';

// Fails the type check when a command has no wrapper. A wrapper without a command fails in
// its own file, which may hold command names only.
export const commands = {
  ...appCommands,
  ...catalogCommands,
  ...historyCommands,
  ...libraryCommands,
  ...localLibraryCommands,
  ...notificationsCommands,
  ...playerCommands,
  ...settingsCommands,
  ...setupCommands,
  ...statsCommands,
  ...trackersCommands,
  ...updatesCommands,
} satisfies Record<CommandName, unknown>;
