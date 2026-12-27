// SPDX-License-Identifier: GPL-3.0-or-later
// What a list has to be like before it is signed (docs/12-updates.md, The manifest). Stricter
// than the app, which leaves out what it cannot read: here a mistake can still be put right.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const SCHEMA = 1;
/** The largest signed file the app reads. */
export const LARGEST_LIST = 1024 * 1024;
const LARGEST_SCRIPT = 1024 * 1024;
const LARGEST_TOOL = 1024 * 1024 * 1024;
const LONGEST_MESSAGE = 300;
const UPSTREAM = 'https://raw.githubusercontent.com/pystardust/ani-cli/';
const BRIDGE =
  /^https:\/\/raw\.githubusercontent\.com\/paukot\/Moonreel\/([0-9a-f]{40})\/(engine\/bridges\/[a-z0-9-]+\/moonreel-bridge\.sh)$/;

/** `ALLOWED_HOSTS` of crates/common/src/http.rs. A test compares the two. */
export const APP_HOSTS = [
  'graphql.anilist.co',
  's4.anilist.co',
  'api.aniskip.com',
  'myanimelist.net',
  'api.myanimelist.net',
  'kitsu.app',
  'github.com',
  'raw.githubusercontent.com',
  'codeload.github.com',
  'objects.githubusercontent.com',
  'release-assets.githubusercontent.com',
];

export const pinOf = (bytes) => ({
  sha256: createHash('sha256').update(bytes).digest('hex'),
  size: bytes.length,
});

/** The commit and the path in this repository, or null for any other address. */
export function bridgeAt(url) {
  const [, commit, file] = BRIDGE.exec(url) ?? [];
  return commit ? { commit, file } : null;
}

// The names of crates/common/src/names.rs. Both are tested against
// engine/fixtures/manifest/names.json.
const isDevice = (name) => /^(con|prn|aux|nul|(com|lpt)[1-9])$/.test(name.split('.')[0].trimEnd().toLowerCase());

export const isFolderName = (name) =>
  /^[a-z0-9][a-z0-9._-]{0,63}$/.test(name) &&
  // `$` also fits before a line break at the end.
  !name.endsWith('\n') &&
  !name.includes('..') &&
  !name.endsWith('.') &&
  !isDevice(name);

export const isInnerPath = (inner) =>
  inner
    .split('/')
    .every((part) => part !== '' && !/[\p{Cc}\\:*?"<>|]/u.test(part) && !/[. ]$/.test(part) && !isDevice(part));

// A check takes a value and where it is, and returns the problems.
const rule = (fits, expected) => (value, at) => (fits(value) ? [] : [`${at}: ${expected}`]);
const text = (fits, expected) => rule((value) => typeof value === 'string' && fits(value), expected);
const oneOf = (...values) => rule((value) => values.includes(value), `one of ${values.join(', ')}`);
const whole = (largest) =>
  rule((value) => Number.isSafeInteger(value) && value >= 1 && value <= largest, `a whole number from 1 to ${largest}`);

const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);

/** A `?` after a name: it may be missing or null. */
const object = (fields) => (value, at) => {
  if (!isObject(value)) return [`${at}: an object`];
  const known = new Set(Object.keys(fields).map((key) => key.replace('?', '')));
  const unknown = Object.keys(value).filter((key) => !known.has(key));
  const checked = Object.entries(fields).flatMap(([key, check]) => {
    const name = key.replace('?', '');
    const isLeftOut = value[name] === undefined || (key.endsWith('?') && value[name] === null);
    if (isLeftOut) return key.endsWith('?') ? [] : [`${at}.${name}: missing`];
    return check(value[name], `${at}.${name}`);
  });
  return [...unknown.map((key) => `${at}.${key}: no such field`), ...checked];
};

const list = (check) => (value, at) => {
  if (!Array.isArray(value)) return [`${at}: a list`];
  return value.flatMap((entry, index) => check(entry, `${at}[${entry?.id ?? index}]`));
};
const filled = (check) => (value, at) => [
  ...(Array.isArray(value) && value.length === 0 ? [`${at}: empty`] : []),
  ...list(check)(value, at),
];

const some = text((value) => value.trim() !== '', 'a text');
const name = text(isFolderName, 'a name of a-z, 0-9, dot, dash and underscore');
const innerPath = text(isInnerPath, 'a path inside the archive');
const appVersion = text((value) => /^\d+\.\d+\.\d+$/.test(value), 'an app version, as 1.2.3');
const isTime = (value) =>
  /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(value) &&
  !Number.isNaN(Date.parse(value)) &&
  // Date.parse makes 2 March of 30 February.
  new Date(value).toISOString().startsWith(value.slice(0, -1));
const time = text(isTime, 'a time, as 2026-12-31T00:00:00Z');
/** What the app may contact at all: `is_public_name` of crates/common/src/http.rs. */
const isPublicName = (host) =>
  host.includes('.') &&
  !/^[\d.]+$/.test(host) &&
  !['', 'localhost', 'local', 'internal'].includes(host.split('.').at(-1));
/** A URL without a port has the one of its scheme. */
const isReachable = (url) => url.protocol === 'https:' && url.port === '' && isPublicName(url.hostname);
const isAddress = (value) => {
  const url = URL.canParse(value) ? new URL(value) : null;
  return url !== null && isReachable(url) && url.href === value && !url.username && !url.password && !url.hash;
};
const address = text(isAddress, 'an https address with a public name and no port');

/** Whether the app follows a redirect to `url` while it fetches a file with these addresses. */
export const isFollowed = (url, urls) =>
  isReachable(url) && [...APP_HOSTS, ...urls.map((own) => new URL(own).hostname)].includes(url.hostname);

const pinned = (largest) => ({
  urls: filled(address),
  sha256: text((value) => /^[0-9a-f]{64}$/.test(value) && value.length === 64, 'a SHA-256 in small letters'),
  size: whole(largest),
});

const pack = object({
  id: name,
  state: oneOf('current', 'superseded', 'revoked'),
  released_at: time,
  min_app_version: appVersion,
  'max_app_version?': appVersion,
  ani_cli_version: name,
  ani_cli_commit: text((value) => /^[0-9a-f]{40}$/.test(value) && value.length === 40, 'a full commit'),
  provider: name,
  mode_scope: oneOf('links', 'all'),
  ani_cli: object(pinned(LARGEST_SCRIPT)),
  'bridge?': object({ protocol: whole(1000), ...pinned(LARGEST_SCRIPT) }),
  selftest_title: some,
  'notes?': some,
});

const tool = object({
  version: name,
  // The app passes over an entry for another system or processor. None is supported.
  os: oneOf('linux'),
  arch: oneOf('x86_64'),
  ...pinned(LARGEST_TOOL),
  // The app knows `7z` too, but cannot unpack it.
  archive: oneOf('none', 'zip', 'tar.gz', 'tar.xz'),
  'keep?': filled(text((value) => isInnerPath(value.replace(/\/$/, '')), 'the beginning of a path in the archive')),
  'unpacked_size?': whole(LARGEST_TOOL),
  bin: filled(object({ name: innerPath, path: innerPath })),
});

const isPlain = (value) => !/[<>`*_[\]]|:\/\/|www\./i.test(value);
const words = (value, at) => {
  if (!isObject(value)) return [`${at}: an object`];
  return [
    ...(value.en === undefined ? [`${at}.en: missing`] : []),
    ...Object.entries(value).flatMap(([language, message]) => [
      ...(/^[a-z]{2,3}(-[A-Za-z0-9]+)*$/.test(language) ? [] : [`${at}.${language}: no language`]),
      ...some(message, `${at}.${language}`),
      ...text((words) => [...words].length <= LONGEST_MESSAGE, `at most ${LONGEST_MESSAGE} characters`)(
        message,
        `${at}.${language}`,
      ),
      ...text(isPlain, 'no markup and no link')(message, `${at}.${language}`),
    ]),
  ];
};

const source = object({
  packs: filled(pack),
  tools: rule(isObject, 'an object'),
  upstream: object({
    untested_url: text(
      (value) => isAddress(value) && value.startsWith(UPSTREAM),
      "an address in upstream's repository",
    ),
  }),
  messages: list(
    object({
      id: name,
      level: oneOf('info', 'warning'),
      'min_app_version?': appVersion,
      'max_app_version?': appVersion,
      text: words,
      'until?': time,
    }),
  ),
});

const twice = (values) => [...new Set(values.filter((value, index) => values.indexOf(value) !== index))];

const order = (one, other) => {
  const [a, b] = [one, other].map((version) => version.split('.').map(Number));
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
};
/** Whether `max` leaves room for `min`. No `max`: every later version. */
const reaches = (max, min) => max == null || order(max, min) >= 0;

const fits = (entry, app) => order(app, entry.min_app_version) >= 0 && reaches(entry.max_app_version, app);

/**
 * The app versions that lose their `current` pack: from one that only other packs are for, up to the
 * next `current` one. Versions that no pack at all is for begin no range: the one that such an app
 * carries always fits it.
 */
function withoutCurrentPack(packs) {
  // Nothing changes between two of these versions, so each stands for all up to the next.
  const starts = packs.flatMap(({ min_app_version: min, max_app_version: max }) => {
    const [major, minor, patch] = max?.split('.') ?? [];
    return max == null ? [min] : [min, `${major}.${minor}.${Number(patch) + 1}`];
  });
  const ranges = [];
  let isOpen = false;
  for (const app of [...new Set(starts)].toSorted(order)) {
    const fitting = packs.filter((entry) => fits(entry, app));
    const hasCurrent = fitting.some(({ state }) => state === 'current');
    const isLeftOut = !hasCurrent && (isOpen || fitting.length > 0);
    if (isLeftOut && !isOpen) ranges.push(`from ${app}`);
    if (!isLeftOut && isOpen) ranges.push(`${ranges.pop()} to below ${app}`);
    isOpen = isLeftOut;
  }
  return ranges;
}

function packProblems(entry, now) {
  const at = `packs[${entry.id}]`;
  const problems = [];
  if (entry.id.startsWith('untested-')) problems.push(`${at}: the ID of an untested pack`);
  const revision = entry.id.slice(`${entry.ani_cli_version}-${entry.provider}-`.length);
  if (entry.id !== `${entry.ani_cli_version}-${entry.provider}-${revision}` || !/^\d+$/.test(revision)) {
    problems.push(`${at}: the ID is <ani-cli version>-<provider>-<bridge revision>`);
  }
  if (Date.parse(entry.released_at) > now) problems.push(`${at}.released_at: in the future`);
  if (!reaches(entry.max_app_version, entry.min_app_version)) problems.push(`${at}: for no app version`);
  if (entry.ani_cli.urls.some((url) => url !== `${UPSTREAM}${entry.ani_cli_commit}/ani-cli`)) {
    problems.push(`${at}.ani_cli.urls: not upstream's repository at the pinned commit`);
  }
  // The others are mirrors.
  if (entry.bridge && !bridgeAt(entry.bridge.urls[0])) {
    problems.push(`${at}.bridge.urls: the first is not a bridge of this repository at a commit`);
  }
  return problems;
}

/** What the app starts of each tool, and what its test asks (docs/11, Managed installs). */
const PROGRAMS = {
  'yt-dlp': ['yt-dlp'],
  ffmpeg: ['ffmpeg', 'ffprobe'],
  'curl-impersonate': ['curl_firefox135', 'curl_chrome136', 'curl_chrome116'],
};
const FFMPEG_BUILD =
  /^https:\/\/github\.com\/FFmpeg-Builds\/FFmpeg-Builds\/releases\/download\/autobuild-(\d{4})-(\d\d)-(\d\d)-/;

const DAY_MS = 24 * 60 * 60_000;

/** When that project deletes a build, unless it is the last one of its month. */
function endOf(url) {
  const [, year, month, day] = FFMPEG_BUILD.exec(url).map(Number);
  return Date.UTC(year, month - 1, day) + 14 * DAY_MS;
}

/**
 * What becomes of a build: that project deletes its daily builds after two weeks and keeps the last
 * one of each month. Which one that is cannot be seen before the month is over, and afterwards
 * not from the address alone. `over`: it is deleted, or the last one of its month is there to
 * take its place.
 */
function fateOf(url, now) {
  const [, year, month, day] = (FFMPEG_BUILD.exec(url) ?? []).map(Number);
  if (!year) return 'unknown';
  if (now < Date.UTC(year, month, 1)) return now < endOf(url) ? 'open' : 'over';
  const daysOfMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  return day > daysOfMonth - 3 ? 'kept' : 'over';
}

/** The builds in the list that are not kept, and the day on which each is deleted. */
export function shortLivedBuilds({ tools }, now) {
  return (tools.ffmpeg ?? []).flatMap(({ os, arch, urls }) =>
    urls
      .filter((url) => ['open', 'over'].includes(fateOf(url, now)))
      .map((url) => ({
        at: `tools.ffmpeg[${os} ${arch}]`,
        until: new Date(endOf(url)).toISOString().slice(0, 10),
        isOver: fateOf(url, now) === 'over',
      })),
  );
}

function addressProblems(key, urls, { now, shortLived, withOver }) {
  const fates = key === 'ffmpeg' ? urls.map((url) => fateOf(url, now)) : [];
  const names = urls.map((url) => new URL(url).pathname);
  return [
    ...(urls.some((url) => /nonfree/i.test(url)) ? ['a nonfree build may not be passed on'] : []),
    // The file behind it changes, and every installation would fail its checksum.
    ...(names.some((path) => /(^|[/_-])latest([/_.-]|$)/i.test(path)) ? ['"latest" is another file every time'] : []),
    ...(fates.includes('unknown') || (fates.includes('over') && !withOver)
      ? ['only the last build of a month at FFmpeg-Builds/FFmpeg-Builds is kept, any other for two weeks']
      : []),
    ...(fates.includes('open') && !shortLived
      ? ['the month of this build is not over, so it may be deleted after two weeks (--short-lived)']
      : []),
  ];
}

function toolProblems(tools, options) {
  const named = Object.entries(tools);
  const shape = named.flatMap(([key, entries]) => [
    ...name(key, `tools.${key}`),
    ...filled(tool)(entries, `tools.${key}`),
  ]);
  if (shape.length > 0) return shape;
  return named.flatMap(([key, entries]) => [
    ...twice(entries.map(({ os, arch }) => `${os} ${arch}`)).map((system) => `tools.${key}: ${system} twice`),
    ...entries.flatMap((entry) => {
      const at = `tools.${key}[${entry.os} ${entry.arch}]`;
      const isPacked = entry.archive !== 'none';
      const programs = entry.bin.map(({ name: program }) => program);
      const isKept = (inner) => entry.keep == null || entry.keep.some((start) => inner.startsWith(start));
      return [
        ...addressProblems(key, entry.urls, options).map((problem) => `${at}.urls: ${problem}`),
        ...(PROGRAMS[key] ?? [])
          .filter((program) => !programs.includes(program))
          .map((program) => `${at}.bin: ${program} is missing`),
        ...entry.bin
          .filter(({ path: inner }) => isPacked && !isKept(inner))
          .map(({ path: inner }) => `${at}.keep: leaves out ${inner}`),
        ...(isPacked && entry.unpacked_size == null ? [`${at}.unpacked_size: missing`] : []),
        ...(!isPacked && (entry.unpacked_size ?? entry.size) !== entry.size
          ? [`${at}.unpacked_size: another size than the file, which is not packed`]
          : []),
      ];
    }),
  ]);
}

/** `bundled.json` describes a pack of the list too, so both have to say the same. */
function bundledProblems(packs, bundled) {
  const entry = packs.find(({ id }) => id === bundled.id);
  if (!entry) return [`packs: the bundled pack ${bundled.id} is not listed`];
  const { path: file, ...bridge } = bundled.bridge;
  const said = { ...bundled, bridge };
  const listed = { ...entry, bridge: entry.bridge && { ...entry.bridge } };
  delete listed.bridge?.urls;
  const differs = (key) => JSON.stringify(sorted(said[key])) !== JSON.stringify(sorted(listed[key]));
  return [
    ...Object.keys(said)
      .filter(differs)
      .map((key) => `packs[${entry.id}].${key}: differs from bundled.json`),
    ...(entry.bridge && bridgeAt(entry.bridge.urls[0])?.file !== file
      ? [`packs[${entry.id}].bridge.urls: another file than in bundled.json`]
      : []),
  ];
}
const sorted = (value) =>
  isObject(value) ? Object.fromEntries(Object.entries(value).toSorted(([a], [b]) => (a < b ? -1 : 1))) : value;

function repositoryProblems(packs, root) {
  return packs
    .filter(({ bridge }) => bridge)
    .flatMap(({ id, bridge }) => {
      const { file } = bridgeAt(bridge.urls[0]);
      const local = path.join(root, file);
      if (!fs.existsSync(local)) return [`packs[${id}].bridge: ${file} is not in the repository`];
      const { sha256, size } = pinOf(fs.readFileSync(local));
      return sha256 === bridge.sha256 && size === bridge.size
        ? []
        : [`packs[${id}].bridge: ${file} has ${size} bytes and the SHA-256 ${sha256}`];
    });
}

/** What is wrong with the source of the list. Empty: nothing that can be seen offline. */
export function sourceProblems(
  value,
  { bundled, root, now, withoutCurrent = false, shortLived = false, withOver = false },
) {
  const shape = source(value, 'source');
  if (shape.length > 0) return shape;

  const { packs, tools, messages } = value;
  const current = packs.filter(({ state }) => state === 'current');
  const overlapping = current.flatMap((one, index) =>
    current
      .slice(index + 1)
      .filter((other) => reaches(one.max_app_version, other.min_app_version))
      .filter((other) => reaches(other.max_app_version, one.min_app_version))
      .map((other) => `packs: ${one.id} and ${other.id} are both current for the same app version`),
  );
  const problems = [
    ...twice(packs.map(({ id }) => id)).map((id) => `packs: ${id} twice`),
    ...twice(messages.map(({ id }) => id)).map((id) => `messages: ${id} twice`),
    ...packs.flatMap((entry) => packProblems(entry, now)),
    ...(withoutCurrent ? [] : withoutCurrentPack(packs)).map(
      (versions) => `packs: none is current for the app ${versions} (--without-current)`,
    ),
    ...overlapping,
    ...toolProblems(tools, { now, shortLived, withOver }),
    ...bundledProblems(packs, bundled),
  ];
  return problems.length > 0 ? problems : repositoryProblems(packs, root);
}

/** What may not change from one list to the next, unless it is said out loud. */
export function changeProblems(previous, next, { drop = [], unrevoke = [] } = {}) {
  return previous.packs.flatMap((old) => {
    const entry = next.packs.find(({ id }) => id === old.id);
    if (!entry) return drop.includes(old.id) ? [] : [`packs: ${old.id} has disappeared (--drop ${old.id})`];
    const isOther = ['ani_cli', 'bridge'].some((key) => old[key]?.sha256 !== entry[key]?.sha256);
    return [
      ...(isOther ? [`packs[${old.id}]: other files under a known ID; they need an ID of their own`] : []),
      ...(old.state === 'revoked' && entry.state !== 'revoked' && !unrevoke.includes(old.id)
        ? [`packs[${old.id}].state: was revoked (--unrevoke ${old.id})`]
        : []),
    ];
  });
}
