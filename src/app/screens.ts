// SPDX-License-Identifier: GPL-3.0-or-later
// The screens of docs/02-screens-and-flows.md. Each is loaded when it is first gone to, with the
// words only it needs, and is drawn once both are there. Home is where the app starts, so its code
// is not waited for.
import type { FlatNamespace } from 'i18next';
import type { ComponentType } from 'react';
import { matchPath } from 'react-router';
import { HomeScreen } from '../screens/home/HomeScreen';
import { loadWords } from './i18n';

export interface Screen {
  path: string;
  /** The translation files it needs beside those the app starts with. */
  words: readonly FlatNamespace[];
  load: () => Promise<ComponentType>;
}

const showScreen = async () => (await import('../screens/show/ShowScreen')).ShowScreen;

/** Those with the bar of the app around them. */
export const SHELL_SCREENS: readonly Screen[] = [
  { path: '/', words: ['home', 'library'], load: async () => HomeScreen },
  {
    path: '/library',
    words: ['home'],
    load: async () => (await import('../screens/library/LocalLibraryScreen')).LocalLibraryScreen,
  },
  {
    path: '/discover',
    words: ['home'],
    load: async () => (await import('../screens/discover/DiscoverScreen')).DiscoverScreen,
  },
  {
    path: '/schedule',
    words: ['home'],
    load: async () => (await import('../screens/schedule/ScheduleScreen')).ScheduleScreen,
  },
  {
    path: '/browse',
    words: ['home'],
    load: async () => (await import('../screens/browse/BrowseScreen')).BrowseScreen,
  },
  { path: '/search', words: [], load: async () => (await import('../screens/search/SearchScreen')).SearchScreen },
  { path: '/show/:anilistId', words: ['library'], load: showScreen },
  { path: '/show/local/:localId', words: ['library'], load: showScreen },
  {
    path: '/watchlist',
    words: ['library'],
    load: async () => (await import('../screens/watchlist/WatchlistScreen')).WatchlistScreen,
  },
  {
    path: '/history',
    words: ['history'],
    load: async () => (await import('../screens/history/HistoryScreen')).HistoryScreen,
  },
  {
    path: '/settings/:page?',
    words: ['settings', 'setup', 'history', 'home'],
    load: async () => (await import('../screens/settings/SettingsScreen')).SettingsScreen,
  },
];

/** Those that have the window to themselves. */
export const FULL_SCREENS: readonly Screen[] = [
  {
    path: '/setup',
    words: ['settings', 'setup'],
    load: async () => (await import('../screens/setup/SetupScreen')).SetupScreen,
  },
  { path: '/watch', words: [], load: async () => (await import('../screens/watch/WatchScreen')).WatchScreen },
];

export const SCREENS = [...SHELL_SCREENS, ...FULL_SCREENS];

/** The screen with its words. What is loaded already is not loaded again. */
export async function loadScreen({ load, words }: Screen): Promise<ComponentType> {
  const [Component] = await Promise.all([load(), loadWords(words)]);
  return Component;
}

export const screenAt = (pathname: string) => SCREENS.find(({ path }) => matchPath(path, pathname));
