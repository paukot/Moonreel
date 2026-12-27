// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment node
import { expect, it } from 'vitest';
import { ico } from './icons.mjs';

it('writes an icon file whose entries point at their images', () => {
  const images = [
    { size: 16, png: Buffer.from('small') },
    { size: 256, png: Buffer.from('the large one') },
  ];
  const file = ico(images);
  expect([file.readUInt16LE(2), file.readUInt16LE(4)]).toEqual([1, 2]);
  images.forEach(({ size, png }, index) => {
    const at = 6 + 16 * index;
    expect([file.readUInt8(at), file.readUInt8(at + 1)]).toEqual([size % 256, size % 256]);
    const from = file.readUInt32LE(at + 12);
    expect(file.subarray(from, from + file.readUInt32LE(at + 8))).toEqual(png);
  });
});
