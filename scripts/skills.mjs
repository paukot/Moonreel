#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Keeps Moonreel's own skills and its pinned third-party skills available to coding
// agents, and proves that the pinned ones are byte for byte what was reviewed.
//
// Layout (skills/ and skills-lock.json are committed; the two dot folders are ignored):
//   skills/<area>/<name>/    project skills (the source of truth)
//   skills-lock.json         pinned third-party skills: source, commit, content hash
//   .agents/skills/<name>    link -> ../../skills/<area>/<name>, or a folder restored
//                            from skills-lock.json
//   .claude/skills/<name>    link -> ../../.agents/skills/<name>
//
// Commands (docs/19-stack.md, "Agent skills"):
//   node scripts/skills.mjs check     offline: every skill resolves, and every pinned
//                                     skill still matches the hash in skills-lock.json
//   node scripts/skills.mjs install   restore missing pinned skills with the pinned
//                                     `skills` tool, then relink the project skills, and
//                                     write CLAUDE.md (ignored by Git) if it is missing
//
// No dependencies.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export const BASE_SKILLS_DIR = 'skills';
export const SKILLS_CLI = 'skills@1.9.0';
export const MIN_NODE = [22, 20, 0];
const AGENTS = ['claude-code', 'antigravity'];
const AGENTS_DIR = path.join('.agents', 'skills');
const CLAUDE_DIR = path.join('.claude', 'skills');
const IS_WIN = process.platform === 'win32';
// The `skills` tool leaves these out of its content hash, so this script does too.
const HASH_EXCLUDED_FILES = new Set(['metadata.json']);
const HASH_EXCLUDED_DIRS = new Set(['.git', '__pycache__', '__pypackages__']);

const isDir = (p) => {
  try {
    return fs.statSync(p).isDirectory();
  } catch {
    return false;
  }
};

const toPosix = (p) => p.split(path.sep).join('/');

const frontmatterName = (skillFile) => {
  const head = fs.readFileSync(skillFile, 'utf8').split(/^---\s*$/m)[1] ?? '';
  return /^name:\s*['"]?([^'"\r\n]+?)['"]?\s*$/m.exec(head)?.[1] ?? null;
};

/** Project skills under `skills/<area>/<name>/SKILL.md`. */
export function discoverAuthored(root) {
  const base = path.join(root, BASE_SKILLS_DIR);
  if (!isDir(base)) return [];
  const found = [];
  for (const area of fs.readdirSync(base).sort()) {
    const areaDir = path.join(base, area);
    if (!isDir(areaDir)) continue;
    for (const name of fs.readdirSync(areaDir).sort()) {
      const dir = path.join(areaDir, name);
      if (!fs.existsSync(path.join(dir, 'SKILL.md'))) continue;
      found.push({ name, area, dir: path.posix.join(BASE_SKILLS_DIR, area, name) });
    }
  }
  return found.sort((a, b) => a.name.localeCompare(b.name));
}

export function readLock(root) {
  const file = path.join(root, 'skills-lock.json');
  if (!fs.existsSync(file)) return {};
  const skills = JSON.parse(fs.readFileSync(file, 'utf8')).skills ?? {};
  for (const name of Object.keys(skills)) {
    // A name is used as a folder name, so it may not leave the skills folders.
    if (!/^[a-z0-9][a-z0-9._-]*$/.test(name)) throw new Error(`skills-lock.json: "${name}" is not a valid skill name`);
  }
  return skills;
}

/** Sorted union of pinned and project skills; the same name in both is an error. */
export function expectedSkills(lockSkills, authored) {
  const pinned = new Set(Object.keys(lockSkills));
  const names = new Set(pinned);
  for (const { name, dir } of authored) {
    if (pinned.has(name)) {
      throw new Error(`Skill "${name}" is both a project skill in skills/ and pinned in skills-lock.json`);
    }
    if (names.has(name)) throw new Error(`Two project skills are named "${name}" (one is ${dir})`);
    names.add(name);
  }
  return [...names].sort();
}

/**
 * Content hash of a skill folder, computed the way the `skills` tool computes
 * `computedHash`: files sorted by path, then path, NUL, byte length, NUL and bytes of
 * each, with CRLF read as LF in text files.
 */
export function folderHash(skillDir) {
  const root = fs.realpathSync(skillDir);
  const files = [];

  const walk = (dir, prefix, ancestors) => {
    const realDir = fs.realpathSync(dir);
    if (ancestors.has(realDir)) return;
    const branch = new Set(ancestors).add(realDir);
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      let directory = entry.isDirectory();
      if (entry.isSymbolicLink()) {
        let target;
        try {
          target = fs.realpathSync(full);
        } catch {
          continue;
        }
        if (target !== root && !target.startsWith(root + path.sep)) continue;
        directory = fs.statSync(target).isDirectory();
      } else if (!directory && !entry.isFile()) {
        continue;
      }
      if (HASH_EXCLUDED_FILES.has(entry.name)) continue;
      if (directory && HASH_EXCLUDED_DIRS.has(entry.name)) continue;
      if (directory) walk(full, `${prefix}${entry.name}/`, branch);
      else {
        const relative = (prefix + entry.name).split('\\').join('/');
        files.push({ path: Buffer.from(relative, 'utf8'), content: readNormalised(full) });
      }
    }
  };

  walk(skillDir, '', new Set());
  files.sort((a, b) => Buffer.compare(a.path, b.path));
  const hash = crypto.createHash('sha256');
  for (const file of files) {
    hash.update(file.path);
    hash.update('\0');
    hash.update(String(file.content.length));
    hash.update('\0');
    hash.update(file.content);
  }
  return hash.digest('hex');
}

const readNormalised = (file) => {
  const content = fs.readFileSync(file);
  if (content.includes(0) || !content.includes('\r\n')) return content;
  return Buffer.from(content.toString('latin1').replaceAll('\r\n', '\n'), 'latin1');
};

/** Creates the links for project skills and removes links whose skill is gone. */
export function linkAuthored(root, authored) {
  fs.mkdirSync(path.join(root, AGENTS_DIR), { recursive: true });
  fs.mkdirSync(path.join(root, CLAUDE_DIR), { recursive: true });

  const place = (linkPath, target) => {
    const resolvedTarget = path.resolve(path.dirname(linkPath), target);
    const existing = fs.lstatSync(linkPath, { throwIfNoEntry: false });
    if (existing && !existing.isSymbolicLink()) {
      throw new Error(`${linkPath} exists and is not a link; remove it (or rename the skill) and retry`);
    }
    if (existing) {
      const current = path.resolve(path.dirname(linkPath), fs.readlinkSync(linkPath));
      if (current === resolvedTarget) return;
      fs.rmSync(linkPath);
    }
    if (IS_WIN) fs.symlinkSync(resolvedTarget, linkPath, 'junction');
    else fs.symlinkSync(target, linkPath, 'dir');
  };

  const authoredNames = new Set(authored.map((s) => s.name));
  const baseDirPrefix = `${path.resolve(root, BASE_SKILLS_DIR)}${path.sep}`;

  for (const { name, dir } of authored) {
    place(path.join(root, AGENTS_DIR, name), path.posix.join('..', '..', dir));
    place(path.join(root, CLAUDE_DIR, name), path.posix.join('..', '..', '.agents', 'skills', name));
  }

  for (const dir of [AGENTS_DIR, CLAUDE_DIR]) {
    for (const entry of fs.readdirSync(path.join(root, dir))) {
      const full = path.join(root, dir, entry);
      if (!fs.lstatSync(full).isSymbolicLink()) continue;
      const resolved = path.resolve(path.dirname(full), fs.readlinkSync(full));
      const isProjectLink = resolved.startsWith(baseDirPrefix);
      if (!fs.existsSync(full) || (isProjectLink && !authoredNames.has(entry))) fs.rmSync(full);
    }
  }
}

/** Checks that every skill resolves for both agents and that pinned skills are unchanged. */
export function checkSkills(root) {
  const authored = discoverAuthored(root);
  const lockSkills = readLock(root);
  const expected = expectedSkills(lockSkills, authored);
  const missing = [];
  const problems = [];

  for (const name of expected) {
    for (const targetDir of [AGENTS_DIR, CLAUDE_DIR]) {
      if (!fs.existsSync(path.join(root, targetDir, name, 'SKILL.md'))) {
        missing.push(`${toPosix(targetDir)}/${name}`);
      }
    }
  }

  for (const { name, dir } of authored) {
    const declared = frontmatterName(path.join(root, dir, 'SKILL.md'));
    if (declared !== name) problems.push(`${dir}/SKILL.md declares name "${declared}", expected "${name}"`);
    for (const targetDir of [AGENTS_DIR, CLAUDE_DIR]) {
      const link = path.join(root, targetDir, name);
      if (fs.existsSync(link) && fs.realpathSync(link) !== fs.realpathSync(path.join(root, dir))) {
        problems.push(`${toPosix(targetDir)}/${name} does not point at ${dir}`);
      }
    }
  }

  for (const [name, entry] of Object.entries(lockSkills)) {
    const dir = path.join(root, AGENTS_DIR, name);
    if (!/^[0-9a-f]{40}$/.test(entry.commit ?? '')) {
      problems.push(`skills-lock.json: "${name}" is not pinned to a full commit`);
    }
    if (!fs.existsSync(path.join(dir, 'SKILL.md'))) continue;
    const claudeDir = path.join(root, CLAUDE_DIR, name);
    if (fs.existsSync(claudeDir) && fs.realpathSync(claudeDir) !== fs.realpathSync(dir)) {
      problems.push(`${toPosix(CLAUDE_DIR)}/${name} is not a link to ${toPosix(AGENTS_DIR)}/${name}`);
    }
    if (fs.lstatSync(dir).isSymbolicLink()) {
      problems.push(`${toPosix(AGENTS_DIR)}/${name} is a link, but "${name}" is a pinned skill`);
      continue;
    }
    const actual = folderHash(dir);
    if (actual !== entry.computedHash) {
      problems.push(
        `${toPosix(AGENTS_DIR)}/${name} differs from the content pinned in skills-lock.json ` +
          `(${actual.slice(0, 12)} instead of ${String(entry.computedHash).slice(0, 12)}): read the change before trusting it; to restore it, delete that folder and run install`,
      );
    }
  }

  const known = new Set(expected);
  const extra = [];
  for (const targetDir of [AGENTS_DIR, CLAUDE_DIR]) {
    const abs = path.join(root, targetDir);
    if (!isDir(abs)) continue;
    for (const name of fs.readdirSync(abs)) {
      if (!known.has(name)) extra.push(`${toPosix(targetDir)}/${name}`);
    }
  }

  return {
    expected,
    authoredCount: authored.length,
    lockCount: Object.keys(lockSkills).length,
    missing,
    problems,
    extra: extra.sort(),
  };
}

const nodeIsNewEnough = (version = process.versions.node) => {
  const have = version.split('.').map(Number);
  for (let i = 0; i < MIN_NODE.length; i += 1) {
    if ((have[i] ?? 0) !== MIN_NODE[i]) return (have[i] ?? 0) > MIN_NODE[i];
  }
  return true;
};

const hasMissingLockedSkill = (root) =>
  Object.keys(readLock(root)).some((name) =>
    [AGENTS_DIR, CLAUDE_DIR].some((dir) => !fs.existsSync(path.join(root, dir, name, 'SKILL.md'))),
  );

const runCli = (root, args) => {
  if (!nodeIsNewEnough()) {
    console.error(`The skills tool needs Node >= ${MIN_NODE.join('.')} (found ${process.versions.node}).`);
    process.exit(1);
  }
  const result = spawnSync(IS_WIN ? 'npx.cmd' : 'npx', ['--yes', SKILLS_CLI, ...args], {
    cwd: root,
    stdio: 'inherit',
    shell: IS_WIN,
    env: { ...process.env, DISABLE_TELEMETRY: '1' },
  });
  if (result.status !== 0) process.exit(result.status ?? 1);
};

const report = (root) => {
  const { expected, authoredCount, lockCount, missing, problems, extra } = checkSkills(root);
  for (const entry of extra)
    console.error(`problem: ${entry} is neither a project skill nor pinned in skills-lock.json`);
  for (const issue of problems) console.error(`problem: ${issue}`);
  if (missing.length > 0) {
    console.error(
      `Missing skill entries:\n${missing.map((m) => `  ${m}`).join('\n')}\n` +
        'Run: node scripts/skills.mjs install, then reload skills or start a new agent session.',
    );
  }
  if (expected.length === 0) {
    console.error(`No skills found under ${BASE_SKILLS_DIR}/ or in skills-lock.json.`);
    return false;
  }
  if (missing.length > 0 || problems.length > 0 || extra.length > 0) return false;
  console.log(`OK: ${authoredCount} project skills linked and ${lockCount} pinned third-party skills unchanged.`);
  return true;
};

const main = () => {
  try {
    run();
  } catch (error) {
    console.error(`skills: ${error.message}`);
    process.exit(1);
  }
};

const run = () => {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const command = process.argv[2] ?? 'check';

  if (command === 'check') {
    process.exit(report(root) ? 0 : 1);
  } else if (command === 'install') {
    if (hasMissingLockedSkill(root)) {
      // --frozen-lockfile: a restore may never rewrite what was pinned.
      runCli(root, ['experimental_install', '--frozen-lockfile', ...AGENTS.flatMap((a) => ['-a', a])]);
    }
    linkAuthored(root, discoverAuthored(root));
    const pointer = path.join(root, 'CLAUDE.md');
    if (!fs.existsSync(pointer)) fs.writeFileSync(pointer, '@AGENTS.md\n');
    process.exit(report(root) ? 0 : 1);
  } else {
    console.error('Usage: node scripts/skills.mjs [check|install]');
    process.exit(2);
  }
};

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
