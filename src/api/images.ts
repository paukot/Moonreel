// SPDX-License-Identifier: GPL-3.0-or-later
// The one place that writes the address of a picture (docs/03, Images). The host fetches and
// caches it: the page never loads one from elsewhere.
import { convertFileSrc } from '@tauri-apps/api/core';
import type { AnilistId } from './bindings/AnilistId';

/** `large` is for a card, `extra_large` for a show page. */
export const coverUrl = (show: AnilistId, size: 'large' | 'extra_large') =>
  convertFileSrc(`cover/${show}/${size}`, 'moonreel-img');

/** The wide picture above a show page. */
export const bannerUrl = (show: AnilistId) => convertFileSrc(`banner/${show}`, 'moonreel-img');

/** A cached video frame thumbnail extracted read-only from a local episode file. */
export const episodeThumbUrl = (fileId: number) => convertFileSrc(`episode-thumb/${fileId}`, 'moonreel-img');

const ANILIST_CDN = 'https://s4.anilist.co/';

/** Proxies and caches an AniList CDN asset (character/staff portrait or recommendation cover). */
export const anilistAssetUrl = (url: string | null | undefined): string | undefined => {
  if (!url || !url.startsWith(ANILIST_CDN)) return undefined;
  const suffix = url.slice(ANILIST_CDN.length);
  if (!suffix || suffix.includes('..') || suffix.includes('\\')) return undefined;
  try {
    return convertFileSrc(`anilist-asset/${suffix}`, 'moonreel-img');
  } catch {
    return undefined;
  }
};
