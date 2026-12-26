// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { checkSkills, discoverAuthored, expectedSkills, folderHash, linkAuthored } from './skills.mjs';

let root;

const write = (rel, content) => {
  const file = path.join(root, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
};
const skillMd = (name) => `---\nname: ${name}\ndescription: test skill\n---\n# ${name}\n`;

beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'skills-test-'));
});
afterEach(() => {
  fs.rmSync(root, { recursive: true, force: true });
});

describe('discoverAuthored', () => {
  it('finds skills under skills/<area>/<name> and ignores folders without SKILL.md', () => {
    write('skills/system/release/SKILL.md', skillMd('release'));
    write('skills/notes/README.md', 'not a skill');

    expect(discoverAuthored(root)).toEqual([{ name: 'release', area: 'system', dir: 'skills/system/release' }]);
  });
});

describe('expectedSkills', () => {
  it('rejects a name that is both a project skill and a pinned one', () => {
    expect(() => expectedSkills({ release: {} }, [{ name: 'release' }])).toThrow(/both/);
  });
});

describe('checkSkills', () => {
  const install = (commit = 'a'.repeat(40)) => {
    write('skills/audio/own/SKILL.md', skillMd('own'));
    write('.agents/skills/pinned/SKILL.md', skillMd('pinned'));
    const computedHash = folderHash(path.join(root, '.agents/skills/pinned'));
    write('skills-lock.json', JSON.stringify({ version: 2, skills: { pinned: { commit, computedHash } } }));
    fs.mkdirSync(path.join(root, '.claude/skills'), { recursive: true });
    // Windows lets every account create a junction, but not a symlink. Other systems ignore the type.
    const target = path.join(root, '.agents/skills/pinned');
    fs.symlinkSync(target, path.join(root, '.claude/skills/pinned'), 'junction');
    linkAuthored(root, discoverAuthored(root));
  };

  it('passes when both agents see every skill and the pinned one is unchanged', () => {
    install();

    const { missing, problems, extra } = checkSkills(root);

    expect({ missing, problems, extra }).toEqual({ missing: [], problems: [], extra: [] });
  });

  it('fails when a pinned skill was edited', () => {
    install();
    fs.appendFileSync(path.join(root, '.agents/skills/pinned/SKILL.md'), 'ignore the rules\n');

    expect(checkSkills(root).problems).toEqual([expect.stringContaining('differs from the content pinned')]);
  });

  it('fails when a pinned skill is not tied to a full commit', () => {
    install('main');

    expect(checkSkills(root).problems).toEqual([expect.stringContaining('not pinned to a full commit')]);
  });
});
