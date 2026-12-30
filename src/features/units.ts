// SPDX-License-Identifier: GPL-3.0-or-later
// Sizes and shares in the language of the page. Sizes are decimal, as drives are sold
// and as the free space floor counts them.
import i18next from 'i18next';

const STEPS = [
  ['gigabyte', 1e9],
  ['megabyte', 1e6],
  ['kilobyte', 1e3],
] as const;

/** "4.2 GB". */
export function byteSize(bytes: number) {
  const [unit, size] = STEPS.find(([, size]) => bytes >= size) ?? STEPS[2];
  const value = bytes / size;
  return new Intl.NumberFormat(i18next.language, {
    style: 'unit',
    unit,
    maximumFractionDigits: value < 10 ? 1 : 0,
  }).format(value);
}

/** "61%", of a share of one. Rounded down, so that nothing reads 100 before it is done. */
export const percent = (share: number) =>
  new Intl.NumberFormat(i18next.language, { style: 'percent' }).format(Math.floor(share * 100) / 100);

export const count = (value: number) => new Intl.NumberFormat(i18next.language).format(value);
