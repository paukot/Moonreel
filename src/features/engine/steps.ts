// SPDX-License-Identifier: GPL-3.0-or-later
import type { TFunction } from 'i18next';

/** The steps of a test, in their order. */
export const STEPS = ['search', 'episodes', 'resolve'] as const;

// Named in full, so that the check of the translation files finds them.
const NAMES = {
  search: 'engine:steps.search',
  episodes: 'engine:steps.episodes',
  resolve: 'engine:steps.resolve',
} as const;

export function stepName(t: TFunction<['engine', 'common', 'errors']>, step: string): string {
  const key = NAMES[step as keyof typeof NAMES];
  // A step of a newer host has only its own name.
  return key ? t(key) : step;
}
