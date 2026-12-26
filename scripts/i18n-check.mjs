#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Checks the translation files (docs/14-i18n-and-accessibility.md, Tooling).
//
//   node scripts/i18n-check.mjs           reads only
//   node scripts/i18n-check.mjs --write   also writes completeness into languages.json
//
// Fails when a language has a key that English lacks, when placeholders differ from the
// English ones, and when an English key is used by no source file.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** Keys put together at run time, which no source file names. */
const RUNTIME_KEYS = [/^errors:/, /^notices:/, /^common:host\./];

const PLURAL = /_(zero|one|two|few|many|other)$/;

/** `{ a: { b: 'x' } }` as `[['a.b', 'x']]`. */
export function flattenLeaves(node, prefix = '') {
  return Object.entries(node).flatMap(([key, value]) => {
    const name = prefix ? `${prefix}.${key}` : key;
    return value && typeof value === 'object' ? flattenLeaves(value, name) : [[name, value]];
  });
}

const placeholders = (text) => new Set([...String(text).matchAll(/\{\{-?\s*([^\s,}]+)[^}]*\}\}/g)].map((m) => m[1]));

/** One language as `ns:key` without plural ending → `{ plural, texts, names }`. */
function messages(namespaces, problems, language) {
  const found = new Map();
  for (const [namespace, tree] of Object.entries(namespaces)) {
    for (const [key, text] of flattenLeaves(tree)) {
      if (typeof text !== 'string') problems.push(`${language}: ${namespace}:${key} is not text`);
      const base = `${namespace}:${key.replace(PLURAL, '')}`;
      const entry = found.get(base) ?? { plural: PLURAL.test(key), texts: [], names: new Set() };
      entry.texts.push({ key: `${namespace}:${key}`, names: placeholders(text) });
      for (const name of placeholders(text)) entry.names.add(name);
      found.set(base, entry);
    }
  }
  return found;
}

/** Whether a source file names the key, in full or below a `useTranslation` of its namespace. */
function isUsed(base, sources) {
  const separator = base.indexOf(':');
  const namespace = base.slice(0, separator);
  const key = base.slice(separator + 1);
  const quoted = (text) => new RegExp(`['"\`]${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}['"\`]`);
  const inFull = quoted(base);
  const alone = quoted(key);
  const namespaceAsked = new RegExp(`useTranslation\\(\\s*\\[?[^)\\]]*['"]${namespace}['"]`);
  return sources.some(
    (source) => inFull.test(source) || (alone.test(source) && (namespace === 'common' || namespaceAsked.test(source))),
  );
}

/**
 * `locales` is `{ tag: { namespace: tree } }`, `sources` the text of every source file.
 * Returns what is wrong and, per language, the percentage of English keys it has.
 */
export function checkI18n({ locales, sources }) {
  const problems = [];
  const english = messages(locales.en ?? {}, problems, 'en');
  const completeness = { en: 100 };

  for (const [language, namespaces] of Object.entries(locales)) {
    if (language === 'en') continue;
    const own = messages(namespaces, problems, language);
    for (const [base, entry] of own) {
      const source = english.get(base);
      if (!source || source.plural !== entry.plural) {
        problems.push(`${language}: ${base} is not in English`);
        continue;
      }
      // A plural form may leave a number out ("one episode"), but never ask for another.
      for (const { key, names } of entry.texts) {
        const extra = [...names].filter((name) => !source.names.has(name));
        const missing = entry.plural ? [] : [...source.names].filter((name) => !names.has(name));
        if (extra.length + missing.length > 0) {
          problems.push(`${language}: ${key} does not have the placeholders of the English text`);
        }
      }
    }
    const translated = [...own.keys()].filter((base) => english.has(base)).length;
    completeness[language] = english.size === 0 ? 100 : Math.floor((translated / english.size) * 100);
  }

  for (const base of english.keys()) {
    if (!RUNTIME_KEYS.some((pattern) => pattern.test(base)) && !isUsed(base, sources)) {
      problems.push(`en: ${base} is used by no source file`);
    }
  }
  return { problems, completeness };
}

const readJson = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));

/** The text of the page's source files; tests would keep a dead key alive. */
function sourceFiles(directory) {
  return fs.readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) return entry.name === 'locales' ? [] : sourceFiles(file);
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [fs.readFileSync(file, 'utf8')] : [];
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const src = fileURLToPath(new URL('../src', import.meta.url));
  const root = path.join(src, 'locales');
  const registryFile = path.join(root, 'languages.json');
  const registry = readJson(registryFile);
  // `en-XA` is written by i18n:pseudo and is not a translation.
  const folders = fs
    .readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && entry.name !== 'en-XA')
    .map((entry) => entry.name);
  const locales = Object.fromEntries(
    folders.map((tag) => {
      // `_notes.json` is for translators and `keyboard.json` is a layout, not text.
      const names = fs
        .readdirSync(path.join(root, tag))
        .filter((name) => name.endsWith('.json') && name !== '_notes.json' && name !== 'keyboard.json');
      return [tag, Object.fromEntries(names.map((name) => [name.slice(0, -5), readJson(path.join(root, tag, name))]))];
    }),
  );

  const { problems, completeness } = checkI18n({ locales, sources: sourceFiles(src) });
  const listed = registry.map((language) => language.tag);
  for (const tag of folders) if (!listed.includes(tag)) problems.push(`${tag}: not in languages.json`);
  for (const tag of listed) if (!folders.includes(tag)) problems.push(`${tag}: listed, but has no folder`);

  if (process.argv.includes('--write')) {
    const written = registry.map((language) => ({
      ...language,
      completeness: completeness[language.tag] ?? language.completeness,
    }));
    fs.writeFileSync(registryFile, `${JSON.stringify(written, null, 2)}\n`);
  }
  for (const problem of problems) console.error(`problem: ${problem}`);
  if (problems.length > 0) process.exit(1);
  console.log(`OK: ${folders.length} language(s) checked.`);
}
