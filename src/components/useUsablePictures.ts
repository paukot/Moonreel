// SPDX-License-Identifier: GPL-3.0-or-later
import { useState } from 'react';
import type { PictureSource } from '../api/images';

/**
 * Leaves out the pictures that could not be shown, each of which is given to `fail`. They are
 * known by their addresses, so that a new one is tried and no old one again.
 */
export function useUsablePictures() {
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const usable = (image: PictureSource | null | undefined) => (image && !failed.has(image.src) ? image : undefined);
  const fail = ({ src }: PictureSource) => setFailed((before) => new Set(before).add(src));
  return [usable, fail] as const;
}
