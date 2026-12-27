// SPDX-License-Identifier: GPL-3.0-or-later
import i18next from 'i18next';

/** A share of one, as the language writes it. */
export const percent = (share: number) =>
  new Intl.NumberFormat(i18next.language, { style: 'percent', maximumFractionDigits: 0 }).format(share);
