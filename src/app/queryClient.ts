// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClient } from '@tanstack/react-query';

export function createQueryClient(): QueryClient {
  // The host is local, so being offline pauses nothing. What is worth retrying, the host
  // retries itself (docs/10-errors-and-recovery.md).
  const options = { networkMode: 'always', retry: false } as const;
  // A window that gets the focus again is no reason to ask the source again: what changes is
  // told by the host's events.
  // Nothing is dropped, so that Back finds its list, and with it the place in it, however long
  // the way took.
  const queries = { ...options, refetchOnWindowFocus: false, refetchOnReconnect: false, gcTime: Infinity };
  return new QueryClient({ defaultOptions: { queries, mutations: options } });
}
