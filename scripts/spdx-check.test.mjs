// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { expect, it } from 'vitest';
import { isSource, unmarked } from './spdx-check.mjs';

it.each([
  ['crates/common/src/lib.rs', true],
  ['index.html', true],
  ['crates/storage/migrations/0001_first_slice.sql', true],
  ['engine/shims/rofi', true],
  ['engine/bridges/miruro-1/moonreel-bridge.sh', true],
  ['package.json', false],
  ['docs/README.md', false],
  ['engine/fixtures/search', false],
  ['src/api/bindings/Airing.ts', false],
  ['src/api/commands.generated.ts', false],
  ['src/styles/theme.generated.css', false],
])('%s is a source file: %s', (file, is) => {
  expect(isSource(file)).toBe(is);
});

it('names the files without the line near their top', () => {
  const content = {
    'a.rs': '// SPDX-License-Identifier: GPL-3.0-or-later\n',
    'b.mjs': '#!/usr/bin/env node\n// SPDX-License-Identifier: GPL-3.0-or-later\n',
    'c.ts': '1\n2\n3\n4\n5\n// SPDX-License-Identifier: GPL-3.0-or-later\n',
    'd.css': 'body {}\n',
    'e.json': '{}',
  };

  expect(unmarked(Object.keys(content), (file) => content[file])).toEqual(['c.ts', 'd.css']);
});
