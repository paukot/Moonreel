// SPDX-License-Identifier: GPL-3.0-or-later
// A year of evenings, for `npm run dev:mock`. The sums need not add up to one another.
import type { StatsOverview } from '../bindings/StatsOverview';
import type { StatsRange } from '../bindings/StatsRange';
import { homeShowFixture } from './catalog';

const HOUR_S = 60 * 60;

const two = (value: number) => String(value).padStart(2, '0');

export function statsFixture(range: StatsRange = 'all'): StatsOverview {
  const share = { month: 0.1, year: 0.7, all: 1 }[range];
  const hours = (names: readonly string[], most: number) =>
    names.map((name, at) => ({ name, seconds: (most * HOUR_S * share) / (at + 1) }));
  const now = new Date();
  // Two days of three, for 20 minutes to a little over 3 hours.
  const days = Array.from({ length: 371 }, (_, ago) => 370 - ago)
    .filter((ago) => ago % 3 !== 2)
    .map((ago) => {
      const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - ago);
      return {
        day: `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`,
        seconds: 1200 + ((ago * 7) % 9) * 1300,
      };
    });
  return {
    watched: {
      seconds: 412 * HOUR_S * share,
      episodes: Math.round(1031 * share),
      shows: Math.round(84 * share),
      finished: Math.round(61 * share),
      streak: 2,
      longest_streak: 19,
      days,
      genres: hours(['Drama', 'Adventure', 'Comedy', 'Mystery', 'Sci-Fi', 'Slice of Life'], 210),
      formats: hours(['TV', 'MOVIE', 'OVA'], 350),
      studios: hours(['Studio Breakwater', 'Moss Works', 'Kelp'], 90),
      years: hours(['2026', '2025', '2019', '2024'], 120),
      scores: [40, 60, 70, 80, 90, 100].map((score, at) => ({ score, shows: [1, 4, 12, 23, 9, 2][at]! })),
    },
    most_watched: [31, 34, 2, 33, 32].map((id, at) => ({
      show: homeShowFixture(id),
      seconds: (30 * HOUR_S * share) / (at + 1),
      episodes: Math.max(1, Math.round((70 * share) / (at + 1))),
    })),
  };
}

export const statsMock = () => ({
  stats_overview: ({ range }: Record<string, unknown>) => statsFixture(range as StatsRange),
});
