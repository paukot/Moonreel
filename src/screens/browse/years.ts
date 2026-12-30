// SPDX-License-Identifier: GPL-3.0-or-later
/** The first year AniList has a season for. */
const FIRST = 1940;

/** The years a show can be of, from the next one down. */
export const years = () => {
  const last = new Date().getFullYear() + 1;
  return Array.from({ length: last - FIRST + 1 }, (_, at) => last - at);
};
