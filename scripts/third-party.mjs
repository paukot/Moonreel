#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Collects the licence texts of everything a built app carries, into src-tauri/notices/, which
// Git ignores and the build puts into the app (docs/13-legal-and-distribution.md, Third-party
// components). Fails when a text is owed and cannot be had.
//
//   node scripts/third-party.mjs     after `npm ci`; runs `cargo metadata`
//
// Crates: what `moonreel-desktop` reaches through normal dependencies on the target being built.
// npm: what package-lock.json does not mark as for development. By hand: ani-cli, SQLite, and
// Tailwind CSS, a development dependency whose base styles are shipped.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { ALLOWED, EXCEPTIONS, satisfies } from './licenses-check.mjs';

const ROOT = 'moonreel-desktop';
const SHIPPED_DEVELOPMENT_PACKAGES = ['tailwindcss'];
const FONT_PACKAGE = /^@fontsource(-variable)?\//;
/** The names a package gives the files that have to travel with it. */
const TEXT_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)/i;
// The order in which a licence is chosen where a package offers several and ships none:
// first those whose text names nobody.
const STANDARD = ['Apache-2.0', 'MPL-2.0', 'MIT', 'BSD-3-Clause'];

/** The crates that are part of the program, from `cargo metadata`. */
export function shippedCrates(metadata, root = ROOT) {
  const packages = new Map(metadata.packages.map((one) => [one.id, one]));
  const nodes = new Map(metadata.resolve.nodes.map((one) => [one.id, one]));
  const start = metadata.packages.find((one) => one.name === root && one.source === null);
  if (!start) throw new Error(`cargo names no crate ${root}`);
  const reached = new Set([start.id]);
  for (const id of reached) {
    for (const dependency of nodes.get(id).deps) {
      // A dependency of a build script or a test is not in the program.
      if (dependency.dep_kinds.some((kind) => kind.kind === null)) reached.add(dependency.pkg);
    }
  }
  return (
    [...reached]
      .map((id) => packages.get(id))
      // Moonreel's own crates come from no registry.
      .filter((one) => one.source !== null)
      .map((one) => ({
        name: one.name,
        version: one.version,
        licence: one.license ?? undefined,
        folder: path.dirname(one.manifest_path),
        authors: one.authors,
      }))
  );
}

/** The npm packages that are part of the interface, from `package-lock.json` in `root`. */
export function shippedNpm(lock, root) {
  return Object.entries(lock.packages)
    .filter(([location, entry]) => {
      if (location === '' || entry.link) return false;
      const name = location.split('node_modules/').pop();
      return !entry.dev || SHIPPED_DEVELOPMENT_PACKAGES.includes(name);
    })
    .map(([location, entry]) => {
      const folder = path.join(root, location);
      const manifest = path.join(folder, 'package.json');
      const { author } = fs.existsSync(manifest) ? JSON.parse(fs.readFileSync(manifest, 'utf8')) : {};
      return {
        name: entry.name ?? location.split('node_modules/').pop(),
        version: entry.version,
        licence: entry.license,
        folder,
        authors: author ? [typeof author === 'string' ? author : author.name] : [],
      };
    });
}

/** The licence and notice files at the top of a package, and of a folder of such a name. */
function textsIn(folder) {
  if (!fs.existsSync(folder)) return [];
  return fs
    .readdirSync(folder, { withFileTypes: true })
    .filter((entry) => TEXT_FILE.test(entry.name))
    .sort((a, b) => a.name.localeCompare(b.name))
    .flatMap((entry) => {
      const found = path.join(folder, entry.name);
      if (!entry.isDirectory()) return [fs.readFileSync(found, 'utf8')];
      return fs
        .readdirSync(found)
        .sort()
        .map((name) => fs.readFileSync(path.join(found, name), 'utf8'));
    });
}

/** The standard texts for a package that ships none, or null when there is no such text. */
function standardTexts(expression, authors, standard) {
  const ids = expression.match(/[^\s()/]+/g).filter((id) => !['OR', 'AND', 'WITH'].includes(id));
  // Every part of an AND is owed; of an OR one is chosen.
  const chosen = / AND /.test(expression)
    ? ids.filter((id) => ALLOWED.includes(id))
    : STANDARD.filter((id) => ids.includes(id)).slice(0, 1);
  if (chosen.length === 0 || !chosen.every((id) => standard.has(id))) return null;
  const by = authors.length > 0 ? ` Authors named by the package: ${authors.join(', ')}.` : '';
  return chosen.map(
    (id) => `This package ships no licence file. The standard text of ${id} follows.${by}\n\n${standard.get(id)}`,
  );
}

/**
 * The list the app shows: every component with the numbers of its texts, and each text once.
 * `given` are components whose texts are passed in rather than read from a folder.
 */
export function collect(components, { standard, given = [] }) {
  const problems = [];
  const texts = [];
  const numbers = new Map();
  const number = (text) => {
    const clean = `${text.replaceAll('\r\n', '\n').trim()}\n`;
    if (!numbers.has(clean)) numbers.set(clean, texts.push(clean) - 1);
    return numbers.get(clean);
  };

  const read = components.map((component) => {
    const { name, version, licence, folder, authors } = component;
    const label = `${name}@${version}`;
    if (typeof licence !== 'string') {
      problems.push(`${label}: states no licence`);
      return null;
    }
    const allowed = FONT_PACKAGE.test(name) ? [...ALLOWED, 'OFL-1.1'] : ALLOWED;
    // Cargo still knows the old form with a slash.
    const expression = licence.replaceAll('/', ' OR ').replaceAll(/\s+/g, ' ');
    const excepted = EXCEPTIONS.some((one) => one.name === name && one.license === licence);
    if (!excepted && !satisfies(expression, allowed)) {
      problems.push(`${label}: ${licence} is not allowed`);
      return null;
    }
    const own = textsIn(folder);
    const found = own.length > 0 ? own : standardTexts(expression, authors, standard);
    if (!found) {
      problems.push(`${label}: ships no licence file, and there is no standard text for ${licence}`);
      return null;
    }
    return { name, version, licence, texts: found };
  });

  const packages = [...read.filter(Boolean), ...given]
    .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))
    .map((one) => ({ ...one, texts: [...new Set(one.texts.map(number))] }));
  return { packages, texts, problems: problems.sort() };
}

/** The same list as one file for the packages of the app. */
export function asText({ packages, texts }) {
  const line = '='.repeat(78);
  const listed = packages.map((one) => `${one.name} ${one.version} (${one.licence})`);
  const sections = texts.map((text, number) => {
    const users = listed.filter((_, at) => packages[at].texts.includes(number));
    return `${line}\n${users.join('\n')}\n${line}\n\n${text}`;
  });
  return `Moonreel includes these components of other projects.\n\n${listed.join('\n')}\n\n${sections.join('\n')}`;
}

/** ani-cli and SQLite are no packages of either kind, and both are in the app. */
function byHand(root, crates) {
  const pin = JSON.parse(fs.readFileSync(path.join(root, 'engine/manifest/bundled.json'), 'utf8'));
  const sqlite = crates.find((one) => one.name === 'libsqlite3-sys');
  const header = sqlite && path.join(sqlite.folder, 'sqlite3/sqlite3.h');
  const version = header && /#define SQLITE_VERSION\s+"([^"]+)"/.exec(fs.readFileSync(header, 'utf8'))?.[1];
  if (!version) throw new Error('the version of the bundled SQLite was not found');
  return [
    {
      name: 'ani-cli',
      version: pin.ani_cli_version,
      licence: 'GPL-3.0-or-later',
      // The text of the licence is the one Moonreel itself is under.
      texts: [fs.readFileSync(path.join(root, 'LICENSE'), 'utf8')],
    },
    {
      name: 'SQLite',
      version,
      licence: 'Public domain',
      texts: ['SQLite is in the public domain: https://sqlite.org/copyright.html\n'],
    },
  ];
}

function targetTriple() {
  // Set by Tauri for the commands it runs before a build.
  const asked = process.env.TAURI_ENV_TARGET_TRIPLE;
  if (asked) return asked;
  const host = /^host: (.+)$/m.exec(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }));
  return host[1];
}

export function build(root) {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--locked', '--format-version', '1', '--filter-platform', targetTriple()], {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const crates = shippedCrates(metadata);
  const lock = JSON.parse(fs.readFileSync(path.join(root, 'package-lock.json'), 'utf8'));
  const standard = new Map(
    fs
      .readdirSync(path.join(root, 'scripts/licences'))
      .map((name) => [path.parse(name).name, fs.readFileSync(path.join(root, 'scripts/licences', name), 'utf8')]),
  );
  return collect([...crates, ...shippedNpm(lock, root)], { standard, given: byHand(root, crates) });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
  const { problems, ...list } = build(root);
  for (const problem of problems) console.error(`problem: ${problem}`);
  if (problems.length > 0) process.exit(1);
  const folder = path.join(root, 'src-tauri/notices');
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(path.join(folder, 'third-party.json'), JSON.stringify(list));
  fs.writeFileSync(path.join(folder, 'THIRD-PARTY-LICENSES.txt'), asText(list));
  console.log(`OK: ${list.packages.length} components, ${list.texts.length} licence texts.`);
}
