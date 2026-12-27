// SPDX-License-Identifier: GPL-3.0-or-later
import type { QueryClient } from '@tanstack/react-query';
import type { Bootstrap } from '../../api/bindings/Bootstrap';
import type { SetupRecord } from '../../api/bindings/SetupRecord';

/** What the host answered that it has recorded now, which the gate of the app reads. */
export function keepRecord(client: QueryClient, setup: SetupRecord): void {
  client.setQueryData<Bootstrap>(['app_bootstrap'], (was) => was && { ...was, setup });
}
