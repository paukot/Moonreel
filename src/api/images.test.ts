// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { coverUrl } from './images';

afterEach(clearMocks);

// The host's side of these addresses is in src-tauri/src/image_protocol_test.rs.
it.each([
  ['linux', 'moonreel-img://localhost/cover%2F7%2Flarge'],
  ['windows', 'http://moonreel-img.localhost/cover%2F7%2Flarge'],
])('writes the address as %s wants it', (system, address) => {
  mockConvertFileSrc(system);

  expect(coverUrl(7, 'large')).toBe(address);
});
