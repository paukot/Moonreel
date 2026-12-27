// SPDX-License-Identifier: GPL-3.0-or-later
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { createHashRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { chooseLanguage, startI18n } from './app/i18n';
import { Providers } from './app/providers';
import { createQueryClient } from './app/queryClient';
import { reportCspViolations } from './app/reportCsp';
import { routes } from './app/router';
import { trackInputMode } from './nav/inputMode';
import './styles/index.css';

// Set by `npm run dev:mock` alone. In a build `DEV` is false, which drops the import.
if (import.meta.env.DEV && import.meta.env.VITE_MOCK_IPC === '1') {
  const { installMocks } = await import('./api/mocks');
  const { scenario } = await import('./api/mocks/scenarios');
  const { answers, player, pictures, engine, setup, storage, update } = scenario(
    new URLSearchParams(location.search).get('mock')?.split(',') ?? [],
  );
  installMocks(answers, player, pictures, engine, setup, storage, update);
}
reportCspViolations();
trackInputMode();
// The system's language until the host says which one was chosen.
await startI18n(chooseLanguage('system', navigator.languages));

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no #root element');

// Once, outside React.
const router = createHashRouter(routes);

createRoot(root).render(
  <StrictMode>
    <Providers client={createQueryClient()}>
      <RouterProvider router={router} />
    </Providers>
  </StrictMode>,
);
