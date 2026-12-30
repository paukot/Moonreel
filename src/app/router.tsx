// SPDX-License-Identifier: GPL-3.0-or-later
// The routes of docs/02-screens-and-flows.md.
import { Navigate, type RouteObject } from 'react-router';
import { Root } from './Root';
import { ScreenError } from './ScreenError';
import { FULL_SCREENS, loadScreen, SHELL_SCREENS, type Screen } from './screens';
import { Shell } from './Shell';

/** Until the first screen is there, what surrounds it is drawn without it. */
const nothing: RouteObject = { HydrateFallback: () => null };

// A screen that is gone to later is waited for with the one before still there.
const route = (screen: Screen): RouteObject => ({
  path: screen.path,
  lazy: async () => ({ Component: await loadScreen(screen) }),
  ...nothing,
  ErrorBoundary: ScreenError,
});

// Development builds only: a build drops the branch, and with it the gallery's code.
const gallery: RouteObject[] = import.meta.env.DEV
  ? [
      {
        path: '/dev/gallery',
        lazy: async () => ({ Component: (await import('../screens/gallery/Gallery')).Gallery }),
        ...nothing,
        ErrorBoundary: ScreenError,
      },
    ]
  : [];

export const routes: RouteObject[] = [
  {
    path: '/',
    Component: Root,
    ErrorBoundary: ScreenError,
    children: [
      {
        Component: Shell,
        children: [...SHELL_SCREENS.map(route), ...gallery, { path: '*', element: <Navigate to="/" replace /> }],
      },
      ...FULL_SCREENS.map(route),
    ],
  },
];
