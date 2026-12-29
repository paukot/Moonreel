// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import { describe, expect, it } from 'vitest';
import { checkI18n, flattenLeaves } from './i18n-check.mjs';
import { pseudo, pseudoText } from './i18n-pseudo.mjs';

const en = {
  common: { hello: 'Hello {{name}}', files_one: 'One file', files_other: '{{count}} files', host: { quit: 'Quit' } },
  settings: { playback: { next: 'Next' } },
  errors: { app: { internal: { title: 'Problem' } } },
};
const sources = [`t('hello', { name }); t('files', { count })`, `useTranslation(['settings']); t('playback.next')`];

describe('checkI18n', () => {
  it('passes English alone, with plural, host and error keys', () => {
    expect(checkI18n({ locales: { en }, sources }).problems).toEqual([]);
  });

  it('finds a key that no source file uses', () => {
    expect(checkI18n({ locales: { en }, sources: [sources[0]] }).problems).toEqual([
      'en: settings:playback.next is used by no source file',
    ]);
  });

  it('finds a key that English lacks and counts what is translated', () => {
    const pl = { common: { hello: 'Cześć {{name}}', gone: 'x' } };
    const { problems, completeness } = checkI18n({ locales: { en, pl }, sources });
    expect(problems).toEqual(['pl: common:gone is not in English']);
    // One of the five English messages, a plural counting once.
    expect(completeness.pl).toBe(20);
  });

  it('finds a wrong placeholder, also in a plural form', () => {
    const pl = { common: { hello: 'Cześć {{imie}}', files_one: 'Plik', files_few: '{{liczba}} pliki' } };
    expect(checkI18n({ locales: { en, pl }, sources }).problems).toEqual([
      'pl: common:hello does not have the placeholders of the English text',
      'pl: common:files_few does not have the placeholders of the English text',
    ]);
  });
});

describe('pseudo', () => {
  it('accents and lengthens text, and leaves placeholders and tags alone', () => {
    expect(pseudoText('Save {{count}} <1>files</1>')).toBe(`[Šávé {{count}} <1>fíléš</1> ${'~'.repeat(11)}]`);
    expect(pseudo({ a: { b: 'no' } })).toEqual({ a: { b: '[ńó ~]' } });
  });
});

describe('the error catalogue and errors.json', () => {
  const document = fs.readFileSync(new URL('../docs/10-errors-and-recovery.md', import.meta.url), 'utf8');
  const catalogue = document.slice(document.indexOf('## Catalogue'), document.indexOf('## Crashes'));
  const errors = JSON.parse(fs.readFileSync(new URL('../src/locales/en/errors.json', import.meta.url), 'utf8'));
  const keys = new Set(flattenLeaves(errors).map(([key]) => key.replace(/_(one|other)$/, '')));
  const modulesOf = (codes) => new Set(codes.map((code) => code.split('.')[0]));

  it('has a title and a body in errors.json for every code of the catalogue', () => {
    // A row whose message is "(none; …)" shows no text.
    const rows = [...catalogue.matchAll(/^\| `([a-z]+\.[a-z_]+)` \|(?:[^|]*)\|(?! \(none)/gm)].map((match) => match[1]);

    expect(rows.length).toBeGreaterThan(30);
    const wanted = [...rows, ...[...modulesOf(rows)].map((module) => `${module}.generic`)];
    expect(wanted.filter((code) => !keys.has(`${code}.title`) || !keys.has(`${code}.body`))).toEqual([]);
  });

  it('has a row in the catalogue for every code of errors.json', () => {
    const rows = [...catalogue.matchAll(/^\| `([a-z]+\.[a-z_]+)` \|/gm)].map((match) => match[1]);
    const documented = new Set([...rows, ...[...modulesOf(rows)].map((module) => `${module}.generic`)]);
    // `updates.app_install_failed.body_disk` is a text of the code `updates.app_install_failed`.
    const codes = new Set([...keys].map((key) => key.split('.').slice(0, 2).join('.')));

    expect([...codes].filter((code) => !documented.has(code))).toEqual([]);
  });
});
