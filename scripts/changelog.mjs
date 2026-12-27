// SPDX-License-Identifier: GPL-3.0-or-later
// Reads CHANGELOG.md, which is built into the app and shown as "What's new", and refuses
// whatever the app could not show as written (docs/12-updates.md, Changelog).

const VERSION = /^## (\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?) \((\d{4}-\d{2}-\d{2})\)$/;
const DATE = /^## (\d{4}-\d{2}-\d{2})$/;
const SECTIONS = { New: 'new', Improved: 'improved', Fixed: 'fixed' };
/** Markup, which would be shown as the characters it is written with. */
const MARKUP = [
  [/\]\(|\]\[|https?:\/\//, 'a link'],
  [/<[A-Za-z!/]/, 'HTML'],
  [/[*`]|(^|\W)_|_(\W|$)/, 'emphasis or code'],
  [/^\|/, 'a table'],
  [/^\s*\d+[.)] /, 'a numbered list'],
];

const isDate = (text) => new Date(`${text}T00:00:00Z`).toJSON()?.startsWith(text) === true;

/**
 * The entries, newest first. Throws with the number of the line that is not one of: the title,
 * an entry's heading, a paragraph of an entry, a section's heading, or a point of a section,
 * which goes on in lines indented by two spaces.
 */
export function parseChangelog(text) {
  const entries = [];
  let titled = false;
  let entry;
  let section;
  // The paragraph or point that a next line may continue.
  let open;
  let at = 0;
  const fail = (what) => {
    throw new Error(`CHANGELOG.md, line ${at}: ${what}`);
  };
  const close = () => {
    open = undefined;
  };
  const end = () => {
    if (section && section.points.length === 0) fail('a section without a point');
    if (entry && entry.intro.length === 0 && entry.sections.length === 0) fail('an entry without text');
    section = undefined;
    close();
  };

  for (const line of text.split(/\r?\n/)) {
    at += 1;
    if (line.trim() === '') {
      close();
      continue;
    }
    const markup = MARKUP.find(([pattern]) => pattern.test(line));
    if (markup) fail(markup[1]);
    if (line === '# Changelog' && !titled) {
      titled = true;
    } else if (!titled) {
      fail('the file starts with "# Changelog"');
    } else if (line.startsWith('## ')) {
      end();
      const [, version, date] = VERSION.exec(line) ?? [line, undefined, DATE.exec(line)?.[1]];
      if (!date || !isDate(date)) fail('an entry is headed by "## <date>" or "## <version> (<date>)"');
      if (entry && date > entry.date) fail('the newest entry comes first');
      entry = { ...(version && { version }), date, intro: [], sections: [] };
      entries.push(entry);
    } else if (line.startsWith('### ')) {
      if (!entry) fail('a section belongs to an entry');
      if (section && section.points.length === 0) fail('a section without a point');
      const name = line.slice(4);
      if (!Object.hasOwn(SECTIONS, name)) fail('a section is "New", "Improved" or "Fixed"');
      section = { kind: SECTIONS[name], points: [] };
      entry.sections.push(section);
      close();
    } else if (line.startsWith('#')) {
      fail('a heading of another level');
    } else if (line.startsWith('- ')) {
      if (!section) fail('a point belongs to a section');
      section.points.push(line.slice(2).trim());
      open = section.points;
    } else if (/^ {2}\S/.test(line)) {
      if (!open || open !== section?.points) fail('only a point goes on in an indented line');
      open[open.length - 1] += ` ${line.trim()}`;
    } else if (/^\s|^[-+] /.test(line)) {
      fail('a nested or other list');
    } else if (!entry) {
      // Under the title: about the file, and not shown.
    } else if (section) {
      fail('a section holds points only');
    } else if (open === entry.intro) {
      open[open.length - 1] += ` ${line.trim()}`;
    } else {
      entry.intro.push(line.trim());
      open = entry.intro;
    }
  }
  end();
  return entries;
}
