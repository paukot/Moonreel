// SPDX-License-Identifier: GPL-3.0-or-later
// Translations (docs/14-i18n-and-accessibility.md). One namespace per file of src/locales/,
// loaded when first asked for; `common` and `errors` before anything is drawn.
import i18next, { type BackendModule, type ResourceKey } from 'i18next';
import { initReactI18next } from 'react-i18next';
import type common from '../locales/en/common.json';
import type errors from '../locales/en/errors.json';
import type settings from '../locales/en/settings.json';
import languages from '../locales/languages.json';

declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'common';
    resources: { common: typeof common; errors: typeof errors; settings: typeof settings };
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

const LISTED = [...languages.map((language) => language.tag), ...(Object.keys(pseudo).length > 0 ? ['en-XA'] : [])];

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
      ns: ['common', 'errors'],
      defaultNS: 'common',
      // React escapes what it draws.
      interpolation: { escapeValue: false },
    });
}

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
