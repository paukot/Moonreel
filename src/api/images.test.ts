// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { coverUrl } from './images';

afterEach(clearMocks);

// The host's side of these addresses is in src-tauri/src/image_protocol_test.rs.
it('writes the address as the host wants it', () => {
  mockConvertFileSrc('linux');

  expect(coverUrl(7, 'large')).toBe('moonreel-img://localhost/cover%2F7%2Flarge');
});
