// SPDX-License-Identifier: GPL-3.0-or-later
// Translations (docs/14-i18n-and-accessibility.md). One namespace per file of src/locales/.
import i18next, { type BackendModule, type FlatNamespace, type ResourceKey } from 'i18next';
import { initReactI18next } from 'react-i18next';
import type a11y from '../locales/en/a11y.json';
import type browse from '../locales/en/browse.json';
import type common from '../locales/en/common.json';
import type errors from '../locales/en/errors.json';
import type history from '../locales/en/history.json';
import type home from '../locales/en/home.json';
import type library from '../locales/en/library.json';
import type local from '../locales/en/local.json';
import type nav from '../locales/en/nav.json';
import type notices from '../locales/en/notices.json';
import type people from '../locales/en/people.json';
import type profile from '../locales/en/profile.json';
import type schedule from '../locales/en/schedule.json';
import type player from '../locales/en/player.json';
import type search from '../locales/en/search.json';
import type settings from '../locales/en/settings.json';
import type setup from '../locales/en/setup.json';
import type show from '../locales/en/show.json';
import type stats from '../locales/en/stats.json';
import languages from '../locales/languages.json';

declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'common';
    resources: {
      a11y: typeof a11y;
      browse: typeof browse;
      common: typeof common;
      errors: typeof errors;
      history: typeof history;
      home: typeof home;
      library: typeof library;
      local: typeof local;
      nav: typeof nav;
      notices: typeof notices;
      people: typeof people;
      profile: typeof profile;
      schedule: typeof schedule;
      player: typeof player;
      search: typeof search;
      settings: typeof settings;
      setup: typeof setup;
      show: typeof show;
      stats: typeof stats;
    };
  }
}

type Messages = { default: ResourceKey };
type Files = Record<string, () => Promise<Messages>>;

// The pseudo-locale is what `npm run i18n:pseudo` writes. It is named apart, so that no
// build carries it.
const pseudo: Files = import.meta.env.DEV ? import.meta.glob<Messages>('../locales/en-XA/*.json') : {};
const files: Files = {
  ...import.meta.glob<Messages>(['../locales/*/*.json', '!../locales/en/_notes.json', '!../locales/en-XA/*.json']),
  ...pseudo,
};
/**
 * What the code the app starts with says: the bar, toasts, errors, what plays. Each screen loads the
 * others it needs before it is drawn (`screens.ts`). A part that waited for its words later would take
 * the whole screen away for a moment, and the focus with it.
 */
export const START_WORDS: readonly FlatNamespace[] = [
  'common',
  'a11y',
  'errors',
  'local',
  'nav',
  'notices',
  'player',
  'search',
  'show',
];

// A development build always offers the pseudo-locale. Until its files are written, it is
// English, key by key.
const LISTED = [...languages.map((language) => language.tag), ...(import.meta.env.DEV ? ['en-XA'] : [])];

const backend: BackendModule = {
  type: 'backend',
  callbackApi: false,
  init: () => {},
  // A file that a language lacks gives nothing, and each of its keys falls back to English.
  read: async (language, namespace) => (await files[`../locales/${language}/${namespace}.json`]?.())?.default ?? {},
};

/** The language for `ui.language` and the system's preferred ones, of those that exist. */
export function chooseLanguage(setting: string, preferred: readonly string[], listed: readonly string[] = LISTED) {
  const find = (tag: string) => listed.find((candidate) => candidate.toLowerCase() === tag.toLowerCase());
  // "system" is not a tag, so it is never found.
  const chosen = find(setting);
  if (chosen) return chosen;
  for (const tag of preferred) {
    const match = find(tag) ?? find(tag.split('-')[0]);
    if (match) return match;
  }
  return 'en';
}

export async function startI18n(language: string): Promise<void> {
  i18next.on('languageChanged', (tag) => {
    document.documentElement.lang = tag;
  });
  await i18next
    .use(backend)
    .use(initReactI18next)
    .init({
      lng: language,
      fallbackLng: 'en',
      ns: [...START_WORDS],
      defaultNS: 'common',
      // React escapes what it draws.
      interpolation: { escapeValue: false },
    });
}

/** Words that are loaded already are not loaded again. */
export const loadWords = (namespaces: readonly FlatNamespace[]): Promise<void> => i18next.loadNamespaces(namespaces);

function leaves(node: object, prefix: string): [string, string][] {
  return Object.entries(node).flatMap(([key, value]) =>
    typeof value === 'string' ? [[`${prefix}.${key}`, value]] : leaves(value as object, `${prefix}.${key}`),
  );
}

/** The `host.*` texts of common.json, with their `{{…}}` left for the host to fill. */
export function hostStrings(): Record<string, string> {
  const of = (language: string) => leaves(i18next.getResource(language, 'common', 'host') ?? {}, 'host');
  return Object.fromEntries([...of('en'), ...of(i18next.language)]);
}
