// SPDX-License-Identifier: GPL-3.0-or-later
// How what is set in Browse is said: on its controls and on the chips under them.
import { useTranslation } from 'react-i18next';
import { FORMATS, genreName, SEASONS, SOURCES, STATUSES } from '../show/facts';
import { NO_FILTERS, type BrowseFilters, type Country, type Range, type Sort } from './filters';

// Named in full, so that the check of the translation files finds them.
export const SORT_NAMES = {
  trending: 'browse:sorts.trending',
  popularity: 'browse:sorts.popularity',
  score: 'browse:sorts.score',
  newest: 'browse:sorts.newest',
  title: 'browse:sorts.title',
} as const satisfies Record<Sort, string>;

export const COUNTRY_NAMES = {
  JP: 'browse:countries.JP',
  KR: 'browse:countries.KR',
  CN: 'browse:countries.CN',
  TW: 'browse:countries.TW',
} as const satisfies Record<Country, string>;

const SCALE_NAMES = {
  score: 'browse:score',
  episodes: 'browse:episodes',
  minutes: 'browse:minutes',
} as const;
export type Scale = keyof typeof SCALE_NAMES;
export const SCALE_KEYS = Object.keys(SCALE_NAMES) as Scale[];

/** One thing that is set, and what lets go of it. */
export interface ActiveFilter {
  key: string;
  words: string;
  without: Partial<BrowseFilters>;
}

const word = <W extends object>(words: W, name: string) => words[name as keyof W];

export function useFilterWords() {
  const { t, i18n } = useTranslation(['browse', 'show', 'common']);
  const number = (value: number) => new Intl.NumberFormat(i18n.language).format(value);
  const units: Record<Scale, (value: number) => string> = {
    score: (value) => t('percent', { number: number(value) }),
    episodes: number,
    minutes: (value) => t('show:minutes', { number: number(value) }),
  };
  const set = (name: string, value: string) => t('common:choice.set', { name, value });

  const range = (scale: Scale, [from, to]: Range) => {
    const say = units[scale];
    if (from !== null && to !== null) return t('between', { from: say(from), to: say(to) });
    if (from !== null) return t('from', { from: say(from) });
    return to === null ? t('common:choice.any') : t('to', { to: say(to) });
  };

  /** Everything that is set but the text and the order, which are always in view. */
  function active(filters: BrowseFilters): ActiveFilter[] {
    const { year, season, country, studio, onDisk, onList } = filters;
    const found: ActiveFilter[] = [];
    const add = (key: string, words: string, without: Partial<BrowseFilters>) => found.push({ key, words, without });
    const each = (name: 'genres' | 'tags' | 'formats' | 'statuses' | 'sources', wordsOf: (value: string) => string) => {
      for (const value of filters[name]) {
        add(`${name}:${value}`, wordsOf(value), { [name]: filters[name].filter((one) => one !== value) });
      }
    };
    each('genres', genreName);
    // AniList's own words.
    each('tags', (tag) => tag);
    if (year !== null) add('year', String(year), { year: null });
    if (season) add('season', t(word(SEASONS, season)), { season: null });
    each('formats', (format) => t(word(FORMATS, format)));
    each('statuses', (status) => t(word(STATUSES, status)));
    each('sources', (source) => set(t('source'), t(word(SOURCES, source))));
    if (country) add('country', t(COUNTRY_NAMES[country]), { country: null });
    for (const scale of SCALE_KEYS) {
      if (filters[scale].every((end) => end === null)) continue;
      add(scale, set(t(SCALE_NAMES[scale]), range(scale, filters[scale])), { [scale]: NO_FILTERS[scale] });
    }
    if (studio) add('studio', set(t('studio'), studio.name), { studio: null });
    if (onDisk) add('onDisk', t('on_disk'), { onDisk: false });
    if (onList !== null) add('onList', t(onList ? 'on_list' : 'off_list'), { onList: null });
    return found;
  }

  return { active, range, set, scaleName: (scale: Scale) => t(SCALE_NAMES[scale]) };
}
