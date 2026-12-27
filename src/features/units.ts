// SPDX-License-Identifier: GPL-3.0-or-later
// Sizes, speeds and shares in the language of the page. Sizes are decimal, as drives are sold
// and as the free space floor counts them.
import i18next from 'i18next';

const STEPS = [
  ['gigabyte', 1e9],
  ['megabyte', 1e6],
  ['kilobyte', 1e3],
] as const;

function inUnit(bytes: number, per: '' | '-per-second') {
  const [unit, size] = STEPS.find(([, size]) => bytes >= size) ?? STEPS[2];
  const value = bytes / size;
  return new Intl.NumberFormat(i18next.language, {
    style: 'unit',
    unit: `${unit}${per}`,
    maximumFractionDigits: value < 10 ? 1 : 0,
  }).format(value);
}

/** "4.2 GB". */
export const byteSize = (bytes: number) => inUnit(bytes, '');

/** "4.2 MB/s". */
export const byteRate = (bytesPerSecond: number) => inUnit(bytesPerSecond, '-per-second');

/** "61%", of a share of one. Rounded down, so that nothing reads 100 before it is done. */
export const percent = (share: number) =>
  new Intl.NumberFormat(i18next.language, { style: 'percent' }).format(Math.floor(share * 100) / 100);

export const count = (value: number) => new Intl.NumberFormat(i18next.language).format(value);

/** "1.8 seconds", in words also for a screen reader. */
export const secondsLong = (seconds: number) =>
  new Intl.NumberFormat(i18next.language, {
    style: 'unit',
    unit: 'second',
    unitDisplay: 'long',
    maximumFractionDigits: 1,
  }).format(seconds);
