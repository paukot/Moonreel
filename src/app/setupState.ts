// SPDX-License-Identifier: GPL-3.0-or-later
// First-run setup route and completion check shared across app routing and shortcuts.
import type { Bootstrap } from '../api/bindings/Bootstrap';

export const SETUP_PAGE = '/setup';

/**
 * Whether the app is the setup now. Without an answer, or with data that cannot be read, nothing
 * can be recorded, and whoever is sent to the setup could never leave it.
 */
export const isSetupDue = (data: Bootstrap | undefined) =>
  Boolean(data && !data.storage_error && !data.setup.completed);
