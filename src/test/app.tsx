// SPDX-License-Identifier: GPL-3.0-or-later
import { render } from '@testing-library/react';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { Providers } from '../app/providers';
import { createQueryClient } from '../app/queryClient';
import { routes } from '../app/router';
import { loadScreen, SCREENS } from '../app/screens';
import { ListSize } from '../components/listSize';

/** The room of the smallest window the app is designed for. */
const ROOM = { width: 1100, height: 700 };

// A test does not wait for a file to be read.
await Promise.all(SCREENS.map(loadScreen));

/** The whole app at `path`, as `main.tsx` puts it together. */
export function openApp(path = '/schedule', room = ROOM) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <Providers client={createQueryClient()}>
      <ListSize.Provider value={room}>
        <RouterProvider router={router} />
      </ListSize.Provider>
    </Providers>,
  );
  return router;
}
