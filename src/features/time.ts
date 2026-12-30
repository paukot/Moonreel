// SPDX-License-Identifier: GPL-3.0-or-later
// Lengths of time in the language of the page.
import i18next from 'i18next';
import { useCallback, useSyncExternalStore } from 'react';

/**
 * How long one timer waits at most for a time of the clock: a browser timer cannot be set for
 * weeks ahead, and does not count the time the computer slept.
 */
export const LOOK_AGAIN_MS = 60_000;

function parts(seconds: number) {
  const whole = Math.max(0, Math.floor(seconds));
  return { hours: Math.floor(whole / 3600), minutes: Math.floor(whole / 60) % 60, seconds: whole % 60 };
}

/** "12:04", with hours only where there are some. */
export const clockTime = (seconds: number) =>
  new Intl.DurationFormat(i18next.language, { style: 'digital', hoursDisplay: 'auto' }).format(parts(seconds));

/** "12 minutes, 4 seconds", for a screen reader. */
export const spokenTime = (seconds: number) =>
  new Intl.DurationFormat(i18next.language, { style: 'long', secondsDisplay: 'always' }).format(parts(seconds));

/** "2 min" or "35 sec", for how long something is or still takes. */
export function shortDuration(seconds: number) {
  const whole = Math.max(1, Math.round(seconds));
  const minutes = Math.round(whole / 60);
  return new Intl.DurationFormat(i18next.language, { style: 'short' }).format(
    whole < 60 ? { seconds: whole } : { hours: Math.floor(minutes / 60), minutes: minutes % 60 },
  );
}

/** "3 July 2026", for a Unix time. */
export const longDate = (then: number) =>
  new Intl.DateTimeFormat(i18next.language, { dateStyle: 'long' }).format(then * 1000);

const AGES = [
  ['day', 86_400],
  ['hour', 3600],
  ['minute', 60],
] as const;

/** "3 days ago", for a Unix time, in the largest unit that fits. */
export function timeAgo(then: number) {
  const age = Math.max(60, Date.now() / 1000 - then);
  const [unit, length] = AGES.find(([, length]) => age >= length) ?? AGES[2];
  return new Intl.RelativeTimeFormat(i18next.language).format(-Math.floor(age / length), unit);
}

/** "in 2 days", for a Unix time that is still to come. */
export function timeUntil(then: number) {
  const left = Math.max(60, then - Date.now() / 1000);
  const [unit, length] = AGES.find(([, length]) => left >= length) ?? AGES[2];
  // Rounded: a little under two days is not "in 1 day".
  return new Intl.RelativeTimeFormat(i18next.language).format(Math.round(left / length), unit);
}

// One clock for whatever counts down, running only while something does.
const counting = new Set<() => void>();
let clock: ReturnType<typeof setInterval> | undefined;

function onSecond(listener: () => void) {
  counting.add(listener);
  clock ??= setInterval(() => counting.forEach((each) => each()), 1000);
  return () => {
    counting.delete(listener);
    if (counting.size) return;
    clearInterval(clock);
    clock = undefined;
  };
}

const isAhead = (then: number) => then * 1000 > Date.now();

/** `timeUntil`, kept true as the time passes. Null once it has come, and where there is none. */
export function useTimeUntil(then: number | null) {
  const subscribe = useCallback(
    (changed: () => void) => {
      if (then === null || !isAhead(then)) return () => {};
      const stop = onSecond(() => {
        changed();
        if (!isAhead(then)) stop();
      });
      return stop;
    },
    [then],
  );
  return useSyncExternalStore(subscribe, () => (then !== null && isAhead(then) ? timeUntil(then) : null));
}
