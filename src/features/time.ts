// SPDX-License-Identifier: GPL-3.0-or-later
// Lengths of time in the language of the page.
import i18next from 'i18next';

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
