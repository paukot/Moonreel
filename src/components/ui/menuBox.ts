// SPDX-License-Identifier: GPL-3.0-or-later

const preventNativeMenu = (event: { preventDefault: () => void }) => event.preventDefault();

/** The box of a menu, however it was opened. */
export const menuBox = {
  className:
    'flex max-w-80 min-w-48 flex-col rounded-lg bg-surface-4 p-1 shadow-raised transition-[opacity,scale] duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 data-starting-style:scale-(--scale-pop) data-ending-style:scale-(--scale-pop) origin-(--transform-origin) light:border light:border-border',
  // The web view's own menu would lie over the open one: a right click, or the Menu key again.
  onContextMenu: preventNativeMenu,
};

/** What scrolls inside the box: the box itself would fade at its edges. */
export const menuScroll = 'min-h-0 overflow-y-auto fade-edges';

/** Same menu surface with zero enter/exit animation for instant-response menus (e.g. video player). */
export const menuBoxInstant = {
  className:
    'flex max-w-80 min-w-48 flex-col rounded-lg bg-surface-4 p-1 shadow-raised light:border light:border-border',
  onContextMenu: preventNativeMenu,
};
