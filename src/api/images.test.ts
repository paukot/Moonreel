// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockConvertFileSrc } from '@tauri-apps/api/mocks';
import { afterEach, expect, it } from 'vitest';
import { bannerOf, coverOf, frameOf } from './images';

afterEach(clearMocks);

// The host's side of these addresses is in src-tauri/src/image_protocol_test.rs.
it('writes the addresses as the host wants them, one for each width it makes', () => {
  mockConvertFileSrc('linux');

  expect(coverOf(7)).toEqual({
    src: 'moonreel-img://localhost/cover%2F7%2F480',
    srcSet:
      'moonreel-img://localhost/cover%2F7%2F160 160w, moonreel-img://localhost/cover%2F7%2F240 240w, ' +
      'moonreel-img://localhost/cover%2F7%2F320 320w, moonreel-img://localhost/cover%2F7%2F480 480w',
  });
  expect(bannerOf(7).src).toBe('moonreel-img://localhost/banner%2F7%2F1920');
  expect(frameOf(3).src).toBe('moonreel-img://localhost/episode-thumb%2F3%2F640');
});
