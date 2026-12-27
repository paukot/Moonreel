// SPDX-License-Identifier: GPL-3.0-or-later
import i18next from 'i18next';
import { afterEach, expect, it } from 'vitest';
import { chooseLanguage, hostStrings } from './i18n';

afterEach(async () => {
  i18next.removeResourceBundle('en', 'common');
  await i18next.reloadResources('en', 'common');
  await i18next.changeLanguage('en');
});

it.each([
  // The setting wins when it names a language there is.
  ['pl', ['en-GB'], 'pl'],
  // Otherwise the system's: the exact tag, then its base language, in order of preference.
  ['system', ['pt-br'], 'pt-BR'],
  ['system', ['de-AT', 'pl-PL'], 'pl'],
  ['xx', ['pl'], 'pl'],
  ['system', ['ja-JP'], 'en'],
])('chooses for %s with the system on %s', (setting, preferred, expected) => {
  expect(chooseLanguage(setting, preferred, ['en', 'pl', 'pt-BR'])).toBe(expected);
});

it('gives the host its texts, falling back to English key by key', async () => {
  i18next.addResourceBundle('en', 'common', { host: { sample: { quit: 'Quit', open: 'Open {{name}}' } } }, true);
  i18next.addResourceBundle('pl', 'common', { host: { sample: { quit: 'Zakończ' } } }, true);

  await i18next.changeLanguage('pl');

  expect(hostStrings()).toMatchObject({ 'host.sample.quit': 'Zakończ', 'host.sample.open': 'Open {{name}}' });
  expect(document.documentElement.lang).toBe('pl');
  i18next.removeResourceBundle('pl', 'common');
});

it('has every namespace from the start, so that no screen waits for words later', () => {
  const files = Object.keys(import.meta.glob(['../locales/en/*.json', '!../locales/en/_notes.json']));
  const missing = files
    .map((file) => file.replace(/^.*\/|\.json$/g, ''))
    .filter((namespace) => !i18next.hasResourceBundle('en', namespace));

  expect(files.length).toBeGreaterThan(0);
  expect(missing).toEqual([]);
});
