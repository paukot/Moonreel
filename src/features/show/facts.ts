// SPDX-License-Identifier: GPL-3.0-or-later
// What is said about a show in words: its title and the facts of it (docs/02, Conventions
// and Show page).
import i18next from 'i18next';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { timeUntil } from '../time';

type Named = Pick<ShowInfo, 'title_english' | 'title_romaji' | 'title_native'>;

/** The title in the language the user chose, else the next of English, romaji and native. */
export function showTitle(info: Named, language: TitleLanguage): string | undefined {
  const titles = { english: info.title_english, romaji: info.title_romaji, native: info.title_native };
  return titles[language] || titles.english || titles.romaji || titles.native || undefined;
}

/** The `lang` of a title in another script than the page's (docs/14). */
export function titleLang(title: string): 'ja' | 'ko' | undefined {
  if (/\p{Script=Hangul}/u.test(title)) return 'ko';
  return /[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}]/u.test(title) ? 'ja' : undefined;
}

// Named in full, so that the check of the translation files finds them.
export const LIST_STATUSES = {
  watching: 'common:list_status.watching',
  planning: 'common:list_status.planning',
  completed: 'common:list_status.completed',
  rewatching: 'common:list_status.rewatching',
  paused: 'common:list_status.paused',
  dropped: 'common:list_status.dropped',
} as const satisfies Record<LibraryStatus, string>;

// AniList's words, in the order a choice of them is offered.
/** AniList's words for the same lists. */
export const ANILIST_LISTS = {
  CURRENT: LIST_STATUSES.watching,
  PLANNING: LIST_STATUSES.planning,
  COMPLETED: LIST_STATUSES.completed,
  REPEATING: LIST_STATUSES.rewatching,
  PAUSED: LIST_STATUSES.paused,
  DROPPED: LIST_STATUSES.dropped,
} as const;

export const FORMATS = {
  TV: 'show:format.tv',
  MOVIE: 'show:format.movie',
  OVA: 'show:format.ova',
  ONA: 'show:format.ona',
  SPECIAL: 'show:format.special',
  TV_SHORT: 'show:format.tv_short',
} as const;

export const STATUSES = {
  FINISHED: 'show:status.finished',
  RELEASING: 'show:status.releasing',
  NOT_YET_RELEASED: 'show:status.not_yet_released',
  CANCELLED: 'show:status.cancelled',
  HIATUS: 'show:status.hiatus',
} as const;

export const SEASONS = {
  WINTER: 'show:meta.seasons.WINTER',
  SPRING: 'show:meta.seasons.SPRING',
  SUMMER: 'show:meta.seasons.SUMMER',
  FALL: 'show:meta.seasons.FALL',
} as const;

export const SOURCES = {
  ORIGINAL: 'show:meta.sources.ORIGINAL',
  MANGA: 'show:meta.sources.MANGA',
  LIGHT_NOVEL: 'show:meta.sources.LIGHT_NOVEL',
  VISUAL_NOVEL: 'show:meta.sources.VISUAL_NOVEL',
  VIDEO_GAME: 'show:meta.sources.VIDEO_GAME',
  NOVEL: 'show:meta.sources.NOVEL',
  WEB_NOVEL: 'show:meta.sources.WEB_NOVEL',
  DOUJINSHI: 'show:meta.sources.DOUJINSHI',
  ANIME: 'show:meta.sources.ANIME',
  OTHER: 'show:meta.sources.OTHER',
} as const;

const GENRES = {
  Action: 'show:genre.action',
  Adventure: 'show:genre.adventure',
  Comedy: 'show:genre.comedy',
  Drama: 'show:genre.drama',
  Ecchi: 'show:genre.ecchi',
  Fantasy: 'show:genre.fantasy',
  Horror: 'show:genre.horror',
  'Mahou Shoujo': 'show:genre.mahou_shoujo',
  Mecha: 'show:genre.mecha',
  Music: 'show:genre.music',
  Mystery: 'show:genre.mystery',
  Psychological: 'show:genre.psychological',
  Romance: 'show:genre.romance',
  'Sci-Fi': 'show:genre.sci_fi',
  'Slice of Life': 'show:genre.slice_of_life',
  Sports: 'show:genre.sports',
  Supernatural: 'show:genre.supernatural',
  Thriller: 'show:genre.thriller',
} as const;

/** While AniList cannot say which there are. */
export const GENRE_NAMES: readonly string[] = Object.keys(GENRES);

/** AniList may have a genre that is not among them, and is then taken at its word. */
export function genreName(genre: string): string {
  const key = GENRES[genre as keyof typeof GENRES];
  return key ? i18next.t(key) : genre;
}

const year = (info: ShowInfo) => info.season_year ?? (info.start_date ? Number(info.start_date.slice(0, 4)) : null);

/** Under a card: format, year and episodes. */
export function cardFacts(info: ShowInfo): string[] {
  const format = FORMATS[info.format as keyof typeof FORMATS];
  return [
    format && i18next.t(format),
    year(info)?.toString(),
    info.episodes_total !== null && i18next.t('show:episode_count_short', { count: info.episodes_total }),
  ].filter((fact): fact is string => !!fact);
}

/**
 * The facts of the show page. The score is out of 10 as on the cards, and out of 100 where it stands
 * beside AniList's other numbers.
 */
export function pageFacts(info: ShowInfo, { outOf = 10 }: { outOf?: 10 | 100 } = {}): string[] {
  const format = FORMATS[info.format as keyof typeof FORMATS];
  const status = STATUSES[info.status as keyof typeof STATUSES];
  const score =
    info.score !== null &&
    (outOf === 100
      ? i18next.t('show:score_percent', { score: info.score })
      : i18next.t('show:score', {
          score: new Intl.NumberFormat(i18next.language, { minimumFractionDigits: 1 }).format(info.score / 10),
        }));
  return [
    format && i18next.t(format),
    year(info)?.toString(),
    status && i18next.t(status),
    info.episodes_total !== null && i18next.t('show:episode_count', { count: info.episodes_total }),
    info.duration_min !== null && i18next.t('show:minutes', { number: info.duration_min }),
    score,
  ].filter((fact): fact is string => !!fact);
}

/** "Episode 12 airs in 2 days", for a show that is still airing. */
export function nextAiring(info: ShowInfo): string | undefined {
  const { status, next_airing_episode: episode, next_airing_at: at } = info;
  if (status !== 'RELEASING' || episode === null || at === null || at * 1000 <= Date.now()) return undefined;
  return i18next.t('show:airs', { episode, when: timeUntil(at) });
}

/** "Starts on 5 January", as far as AniList knows the day. */
export function startsOn(info: ShowInfo): string {
  const [from, month, day] = (info.start_date ?? '').split('-').map(Number);
  if (!from) return i18next.t('show:not_aired');
  const format: Intl.DateTimeFormatOptions = {
    day: day ? 'numeric' : undefined,
    month: month ? 'long' : undefined,
    // The year is left out where it goes without saying.
    year: day && from === new Date().getFullYear() ? undefined : 'numeric',
    timeZone: 'UTC',
  };
  const date = new Date(Date.UTC(from, (month || 1) - 1, day || 1));
  // A day is started "on", a month or a year "in": a sentence of its own for a translator.
  return i18next.t(day ? 'show:starts_on' : 'show:starts_in', {
    date: new Intl.DateTimeFormat(i18next.language, format).format(date),
  });
}

const CHARACTER_ROLES = {
  MAIN: 'show:role.MAIN',
  SUPPORTING: 'show:role.SUPPORTING',
  BACKGROUND: 'show:role.BACKGROUND',
} as const;

/** How large the part of a character is. Nothing for a word that is not known. */
export function characterRole(role: string | null): string | undefined {
  const name = CHARACTER_ROLES[role as keyof typeof CHARACTER_ROLES];
  return name && i18next.t(name);
}
