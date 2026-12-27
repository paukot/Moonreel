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
  paused: 'common:list_status.paused',
  dropped: 'common:list_status.dropped',
} as const satisfies Record<LibraryStatus, string>;

const FORMATS = {
  TV: 'show:format.tv',
  MOVIE: 'show:format.movie',
  OVA: 'show:format.ova',
  ONA: 'show:format.ona',
  SPECIAL: 'show:format.special',
  TV_SHORT: 'show:format.tv_short',
} as const;

const STATUSES = {
  FINISHED: 'show:status.finished',
  RELEASING: 'show:status.releasing',
  NOT_YET_RELEASED: 'show:status.not_yet_released',
  CANCELLED: 'show:status.cancelled',
  HIATUS: 'show:status.hiatus',
} as const;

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

/** The facts of the show page. */
export function pageFacts(info: ShowInfo): string[] {
  const format = FORMATS[info.format as keyof typeof FORMATS];
  const status = STATUSES[info.status as keyof typeof STATUSES];
  const score =
    info.score !== null &&
    new Intl.NumberFormat(i18next.language, { minimumFractionDigits: 1 }).format(info.score / 10);
  return [
    format && i18next.t(format),
    year(info)?.toString(),
    status && i18next.t(status),
    info.episodes_total !== null && i18next.t('show:episode_count', { count: info.episodes_total }),
    info.duration_min !== null && i18next.t('show:minutes', { number: info.duration_min }),
    score && i18next.t('show:score', { score }),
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
