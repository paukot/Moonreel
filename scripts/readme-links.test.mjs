// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
// Every relative link in the README and in the index of the documents leads to a file that
// is there, and every anchor to a heading of it. Addresses outside the repository are not
// fetched.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const root = fileURLToPath(new URL('..', import.meta.url));

/** The anchor GitHub gives a heading. */
const slug = (heading) =>
  heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N} _-]/gu, '')
    .replaceAll(' ', '-');

const prose = (file) => readFileSync(file, 'utf8').replace(/^```[\s\S]*?^```/gm, '');

const anchors = (file) => new Set([...prose(file).matchAll(/^#{1,6} (.+)$/gm)].map(([, heading]) => slug(heading)));

/** The links of a document that lead nowhere in the repository. */
function broken(document) {
  const from = resolve(root, document);
  return [...prose(from).matchAll(/\]\(([^)\s]+)\)/g)]
    .map(([, link]) => link)
    .filter((link) => !/^[a-z]+:/i.test(link))
    .filter((link) => {
      const [path, anchor] = link.split('#');
      const file = path ? resolve(dirname(from), path) : from;
      return !existsSync(file) || (anchor !== undefined && !anchors(file).has(anchor));
    });
}

describe('the links of the README and the index of the documents', () => {
  it.each(['README.md', 'docs/README.md'])('lead to files and headings that are there: %s', (document) => {
    expect(broken(document)).toEqual([]);
  });

  it('are compared with anchors made as GitHub makes them', () => {
    expect(slug("The project's public face")).toBe('the-projects-public-face');
    expect(anchors(resolve(root, 'docs/11-platforms-and-packaging.md'))).toContain('build');
  });
});
