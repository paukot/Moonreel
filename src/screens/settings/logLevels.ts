// SPDX-License-Identifier: GPL-3.0-or-later
// Log level labels shared between the log viewer dialog and the advanced settings page.
import type { LogLevel } from '../../api/bindings/LogLevel';

/** The words of the levels, the gravest first. */
export const LEVEL_NAMES = {
  error: 'settings:advanced.level.error',
  warn: 'settings:advanced.level.warn',
  info: 'settings:advanced.level.info',
  debug: 'settings:advanced.level.debug',
} as const satisfies Record<LogLevel, string>;

export const LEVELS = Object.keys(LEVEL_NAMES) as LogLevel[];
