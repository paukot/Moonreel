// SPDX-License-Identifier: GPL-3.0-or-later
// The routes of docs/02-screens-and-flows.md.
import { Navigate, type RouteObject } from 'react-router';
import { HistoryScreen } from '../screens/history/HistoryScreen';
import { HomeScreen } from '../screens/home/HomeScreen';
import { DownloadLibraryScreen, DownloadQueueScreen, PlayerScreen, SetupScreen } from '../screens/placeholders';
import { SearchScreen } from '../screens/search/SearchScreen';
import { SettingsScreen } from '../screens/settings/SettingsScreen';
import { ShowScreen } from '../screens/show/ShowScreen';
import { WatchlistScreen } from '../screens/watchlist/WatchlistScreen';
import { Root } from './Root';
import { ScreenError } from './ScreenError';
import { Shell } from './Shell';

const screen = (path: string, Component: RouteObject['Component']): RouteObject => ({
  path,
  Component,
  ErrorBoundary: ScreenError,
});

// Development builds only: a build drops the branch, and with it the gallery's code.
const gallery: RouteObject[] = import.meta.env.DEV
  ? [
      {
        path: 'dev/gallery',
        lazy: async () => ({ Component: (await import('../screens/gallery/Gallery')).Gallery }),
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
        children: [
          { index: true, Component: HomeScreen, ErrorBoundary: ScreenError },
          screen('search', SearchScreen),
          screen('show/:anilistId', ShowScreen),
          screen('show/local/:localId', ShowScreen),
          screen('watchlist', WatchlistScreen),
          { path: 'downloads', element: <Navigate to="/downloads/queue" replace /> },
          screen('downloads/queue', DownloadQueueScreen),
          screen('downloads/library', DownloadLibraryScreen),
          screen('history', HistoryScreen),
          screen('settings/:page?', SettingsScreen),
          ...gallery,
          { path: '*', element: <Navigate to="/" replace /> },
        ],
      },
      screen('setup', SetupScreen),
      screen('watch', PlayerScreen),
    ],
  },
];
