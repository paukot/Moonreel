// SPDX-License-Identifier: GPL-3.0-or-later
// How the picture can be drawn, for the menu and the keys alike.

/** As mpv takes them. */
export const ASPECT_RATIOS = [
  { value: '-1', key: 'player:menu.aspect_auto' },
  { value: '16:9', key: 'player:menu.aspect_16_9' },
  { value: '4:3', key: 'player:menu.aspect_4_3' },
  { value: '21:9', key: 'player:menu.aspect_21_9' },
  { value: '1:1', key: 'player:menu.aspect_1_1' },
] as const;

/** The steps of the `Z` key, in percent. */
export const ZOOM_STEPS = [100, 110, 125, 150] as const;

/** mpv counts the zoom in doublings: 1 is twice the size. */
export const zoomPercent = (zoom: number) => Math.round(2 ** zoom * 100);
export const zoomOf = (percent: number) => Number(Math.log2(percent / 100).toFixed(4));
