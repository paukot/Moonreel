// SPDX-License-Identifier: GPL-3.0-or-later
import i18next from 'i18next';

/** "a, b and c", in the language of the page. */
export const listed = (parts: string[]) => new Intl.ListFormat(i18next.language).format(parts);
