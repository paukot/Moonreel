// SPDX-License-Identifier: GPL-3.0-or-later
// The days of the week the season is filtered by, each a `Date.getDay` number as text.
import type { ShowInfo } from '../../api/bindings/ShowInfo';

/** Monday first. */
export const DAYS: readonly string[] = ['1', '2', '3', '4', '5', '6', '0'];
export const ALL_DAYS = 'all';

/** The 1st of January 2024 was a Monday. */
export const weekday = (day: string, width: 'short' | 'long', language: string) =>
  new Intl.DateTimeFormat(language, { weekday: width }).format(new Date(2024, 0, Number(day) || 7));

/** The shows whose next episode airs on that day, where the user is. */
export const airingOn = (shows: readonly ShowInfo[], day: string) =>
  day === ALL_DAYS
    ? shows
    : shows.filter(({ next_airing_at: at }) => at !== null && String(new Date(at * 1000).getDay()) === day);
