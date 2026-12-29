// SPDX-License-Identifier: GPL-3.0-or-later
// The list of a release, `latest.json`, from which Moonreel learns of a new version and which
// becomes `beta.json` (docs/12-updates.md, The app). What the app would refuse is refused here.
import { isSignedBy, readKey, trustedComment } from './minisign.mjs';
import { parseChangelog } from './changelog.mjs';

/** Of crates/updates/src/app.rs. */
const LONGEST_TEXT = 500;
const MOST_TEXTS = 60;
const LARGEST_LIST = 256 * 1024;

const HEADINGS = { new: 'New', improved: 'Improved', fixed: 'Fixed' };

/**
 * As numbers. A suffix such as `-beta.1` is refused: Debian would take that version for a newer
 * one than the release without it, and Arch does not allow it.
 */
export function versionNumbers(version) {
  const parts = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(version);
  if (!parts) throw new Error(`"${version}" is not a version like 1.2.3`);
  return parts.slice(1).map(Number);
}

export function isNewer(version, than) {
  const other = versionNumbers(than);
  const differs = versionNumbers(version)
    .map((number, at) => number - other[at])
    .find((difference) => difference !== 0);
  return differs !== undefined && differs > 0;
}

/** The files of a release, as Tauri's bundler and packaging/in-container.sh name them. */
export const releaseFiles = (version) => ({
  appimage: `Moonreel_${version}_amd64.AppImage`,
  tarball: `Moonreel_${version}_linux-x86_64.tar.gz`,
  deb: `Moonreel_${version}_amd64.deb`,
  rpm: `Moonreel-${version}-1.x86_64.rpm`,
  sums: 'SHA256SUMS',
  sources: 'THIRD-PARTY-SOURCES.md',
});

/** The entry of the version in the changelog, which has to be the newest one. */
export function changesOf(changelog, version) {
  const [entry] = parseChangelog(changelog);
  if (entry?.version !== version) {
    throw new Error(`the newest entry of CHANGELOG.md is not headed by "## ${version} (<date>)"`);
  }
  const texts = [...entry.intro, ...entry.sections.flatMap(({ points }) => points)];
  if (texts.length > MOST_TEXTS) {
    throw new Error(`the changelog entry has ${texts.length} paragraphs and points, and the app shows ${MOST_TEXTS}`);
  }
  const long = texts.find((text) => Array.from(text).length > LONGEST_TEXT);
  if (long) throw new Error(`longer than the ${LONGEST_TEXT} characters the app shows: "${long.slice(0, 60)}…"`);
  return entry;
}

/** The entry as plain text, for the page of the release and for others who read the list. */
export const plainNotes = ({ intro, sections }) =>
  [
    ...intro,
    ...sections.map(({ kind, points }) => [`${HEADINGS[kind]}:`, ...points.map((point) => `- ${point}`)].join('\n')),
  ].join('\n\n');

/** The public key in `plugins.updater.pubkey`: Tauri writes the whole key file as base64. */
export function updaterKey(pubkey) {
  if (!pubkey) throw new Error('src-tauri/tauri.conf.json has no updater key');
  return readKey(Buffer.from(pubkey, 'base64').toString());
}

const signedVersion = (signature) =>
  trustedComment(Buffer.from(signature, 'base64').toString())
    ?.split('\t')
    .find((field) => field.startsWith('version:'))
    ?.slice('version:'.length);

/**
 * Refuses a signature that the app would. Tauri only warns when the key that signs is not the
 * one in the app, and without the version in it an old file could be passed off as a new one.
 */
export function checkSignature({ key, signature, bytes, version }) {
  if (!isSignedBy(key, Buffer.from(signature, 'base64').toString(), bytes)) {
    throw new Error('the AppImage is not signed with the updater key of src-tauri/tauri.conf.json');
  }
  if (signedVersion(signature) !== version) throw new Error(`the signature is not for version ${version}`);
}

const downloads = (repository, version) => `${repository}/releases/download/v${version}`;

export function makeFeed({ version, repository, changes, signature, now }) {
  const feed = {
    version,
    notes: plainNotes(changes),
    changes,
    pub_date: now.toISOString(),
    platforms: {
      'linux-x86_64': { signature, url: `${downloads(repository, version)}/${releaseFiles(version).appimage}` },
    },
  };
  checkFeed(feed, { version, repository });
  return feed;
}

/** Refuses a list that is not of this version, before a channel leads to it. */
export function checkFeed(feed, { version, repository }) {
  const platforms = Object.entries(feed.platforms ?? {});
  if (feed.version !== version) throw new Error(`the list is of version ${feed.version}, not ${version}`);
  if (feed.changes?.version !== version) throw new Error(`the changes in the list are not those of ${version}`);
  if (platforms.length === 0) throw new Error('the list names no file');
  for (const [platform, { url, signature }] of platforms) {
    const name = url.slice(downloads(repository, version).length + 1);
    if (url !== `${downloads(repository, version)}/${name}` || !/^[\w.-]+$/.test(name)) {
      throw new Error(`${platform}: ${url} is not a file of this release`);
    }
    if (signedVersion(signature) !== version) throw new Error(`${platform}: the signature is not for ${version}`);
  }
  const size = Buffer.byteLength(JSON.stringify(feed, null, 2));
  if (size > LARGEST_LIST) throw new Error(`the list has ${size} bytes, and the app reads ${LARGEST_LIST}`);
}
