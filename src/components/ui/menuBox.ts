// SPDX-License-Identifier: GPL-3.0-or-later

const preventNativeMenu = (event: { preventDefault: () => void }) => event.preventDefault();

/** The box of a menu, however it was opened. */
export const menuBox = {
  className:
    'max-w-80 min-w-48 rounded-md bg-surface-4 p-1 shadow-raised transition-opacity duration-(--duration-base) ease-standard data-ending-style:opacity-0 data-ending-style:ease-exit data-starting-style:opacity-0 light:border light:border-border',
  // The web view's own menu would lie over the open one: a right click, or the Menu key again.
  onContextMenu: preventNativeMenu,
};

/** Same menu surface with zero enter/exit animation for instant-response menus (e.g. video player). */
export const menuBoxInstant = {
  className: 'max-w-80 min-w-48 rounded-md bg-surface-4 p-1 shadow-raised light:border light:border-border',
  onContextMenu: preventNativeMenu,
};
