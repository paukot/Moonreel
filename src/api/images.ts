// SPDX-License-Identifier: GPL-3.0-or-later
// The one place that writes the address of a picture (docs/03, Images). The host fetches, shrinks
// and caches it: the page never loads one from elsewhere.
import { convertFileSrc } from '@tauri-apps/api/core';
import type { AnilistId } from './bindings/AnilistId';

/** A picture, and the narrower ones the host makes of it, for the page to choose from. */
export interface PictureSource {
  /** Also what tells two pictures apart. */
  src: string;
  srcSet?: string;
}

const address = (path: string) => convertFileSrc(path, 'moonreel-img');

/** `widths` as the host has them, the widest last. */
function atWidths(path: string, widths: readonly [...number[], number]): PictureSource {
  const addresses = widths.map((width) => ({ width, src: address(`${path}/${width}`) }));
  return {
    src: address(`${path}/${Math.max(...widths)}`),
    srcSet: addresses.map(({ width, src }) => `${src} ${width}w`).join(', '),
  };
}

export const coverOf = (show: AnilistId) => atWidths(`cover/${show}`, [160, 240, 320, 480]);

/** The wide picture above a show page. */
export const bannerOf = (show: AnilistId) => atWidths(`banner/${show}`, [960, 1920]);

/** A frame of a local episode file, which is only read. */
export const frameOf = (fileId: number) => atWidths(`episode-thumb/${fileId}`, [320, 640]);

const ANILIST_CDN = 'https://s4.anilist.co/';

/** A picture of AniList's by its own address: a portrait, or the cover of a recommended show. */
export const anilistPicture = (url: string | null | undefined): PictureSource | undefined => {
  if (!url || !url.startsWith(ANILIST_CDN)) return undefined;
  const suffix = url.slice(ANILIST_CDN.length);
  if (!suffix || suffix.includes('..') || suffix.includes('\\')) return undefined;
  try {
    return { src: address(`anilist-asset/${suffix}`) };
  } catch {
    return undefined;
  }
};
