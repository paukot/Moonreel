// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider, type QueryClient } from '@tanstack/react-query';
import { Suspense, type ReactNode } from 'react';
import { TooltipProvider } from '../components/ui/Tooltip';

export function Providers({ client, children }: { client: QueryClient; children: ReactNode }) {
  return (
    <QueryClientProvider client={client}>
      <TooltipProvider>
        <Suspense>{children}</Suspense>
      </TooltipProvider>
    </QueryClientProvider>
  );
}
