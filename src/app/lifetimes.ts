// SPDX-License-Identifier: GPL-3.0-or-later
// How long an answer of the host is as good as a new one, by the kind of data. What is not named
// here is read again each time it is drawn anew: it holds times that pass by themselves, or what
// can change outside the app. A write or an event marks any of them as old at once.

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** Changes only by what the page writes or the host tells of: the settings, the history, local files. */
export const UNTIL_TOLD = Infinity;

/** The host keeps no answer of a search, and asks AniList each time (docs/07). */
export const ASKED_ANEW = 5 * MINUTE;

/**
 * The host keeps a page of the filtered catalog as long. Back to a long list then asks AniList for
 * none of its pages again.
 */
export const KEPT_PAGES = HOUR;

/** The host keeps the genres and tags of AniList for 7 days. */
export const GENRES_AND_TAGS = 24 * HOUR;

/** The host keeps episode titles for 7 days, and does not say how old they are by now. */
export const EPISODE_TITLES = 30 * MINUTE;
