// SPDX-License-Identifier: GPL-3.0-or-later
// Storage failure classification shared by the setup gate and storage recovery screen.
import type { Bootstrap } from '../api/bindings/Bootstrap';
import type { CommandError } from '../api/bindings/CommandError';

const WHOLE_SCREEN = ['storage.corrupt', 'storage.migration_failed'];

/** The failure that leaves nothing of the app to show. Any other is told in a banner. */
export function storageFailure(data: Bootstrap | undefined): CommandError | undefined {
  const error = data?.storage_error;
  return error && WHOLE_SCREEN.includes(error.code) ? error : undefined;
}
