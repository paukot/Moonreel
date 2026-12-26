// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider } from '@tanstack/react-query';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './app/App';
import { createQueryClient } from './app/queryClient';
import { reportCspViolations } from './app/reportCsp';

// Set by `npm run dev:mock` alone. In a build `DEV` is false, which drops the import.
if (import.meta.env.DEV && import.meta.env.VITE_MOCK_IPC === '1') {
  const { installMocks } = await import('./api/mocks');
  installMocks();
}
reportCspViolations();

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no #root element');

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={createQueryClient()}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
);
