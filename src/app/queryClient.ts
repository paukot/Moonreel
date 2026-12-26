// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClient } from '@tanstack/react-query';

export function createQueryClient(): QueryClient {
  // The host is local, so being offline pauses nothing. What is worth retrying, the host
  // retries itself (docs/10-errors-and-recovery.md).
  const options = { networkMode: 'always', retry: false } as const;
  return new QueryClient({ defaultOptions: { queries: options, mutations: options } });
}
