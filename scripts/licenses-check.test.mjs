// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { ALLOWED, checkLock, satisfies } from './licenses-check.mjs';

const lock = (packages) => ({ packages: { '': { name: 'app' }, ...packages } });

describe('checkLock', () => {
  it('rejects an unknown licence and a missing one', () => {
    const problems = checkLock(
      lock({
        'node_modules/a': { version: '1.0.0', license: 'MIT' },
        'node_modules/b': { version: '2.0.0', license: 'SSPL-1.0' },
        'node_modules/a/node_modules/c': { version: '3.0.0' },
      }),
      [],
    );

    expect(problems).toEqual(['b@2.0.0: SSPL-1.0 is not allowed', 'c@3.0.0: states no licence']);
  });

  it('honours an exception for that package and licence only', () => {
    const exceptions = [{ name: 'b', license: 'BlueOak-1.0.0', reason: 'test' }];
    const packages = (license) => lock({ 'node_modules/b': { version: '2.0.0', license } });

    expect(checkLock(packages('BlueOak-1.0.0'), exceptions)).toEqual([]);
    expect(checkLock(packages('SSPL-1.0'), exceptions)).toEqual(['b@2.0.0: SSPL-1.0 is not allowed']);
  });

  it('allows the font licence for fonts only', () => {
    const entry = { version: '1.0.0', license: 'OFL-1.1' };

    expect(checkLock(lock({ 'node_modules/@fontsource-variable/manrope': entry }), [])).toEqual([]);
    expect(checkLock(lock({ 'node_modules/manrope': entry }), [])).toHaveLength(1);
  });
});

describe('satisfies', () => {
  it.each([
    ['(MIT OR GPL-9.0)', true],
    ['MIT AND GPL-9.0', false],
    ['(GPL-9.0 OR MIT) AND ISC', true],
    ['Apache-2.0 WITH LLVM-exception', true],
    ['Apache-2.0 WITH Other-exception', false],
    ['MIT GPL-9.0', false],
  ])('%s', (expression, expected) => {
    expect(satisfies(expression, ALLOWED)).toBe(expected);
  });
});
