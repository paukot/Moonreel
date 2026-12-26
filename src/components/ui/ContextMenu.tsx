// SPDX-License-Identifier: GPL-3.0-or-later
import { ContextMenu as BaseContextMenu } from '@base-ui/react/context-menu';
import type { KeyboardEvent, ReactNode } from 'react';
import { menuBox } from './menuBox';

/**
 * Shift+F10 and the Menu key open the menu at what has the focus. Not every web view sends the
 * event itself, and where it does it names no useful place, so the key is turned into one.
 */
function openOnKeys(event: KeyboardEvent) {
  if (event.key !== 'ContextMenu' && !(event.key === 'F10' && event.shiftKey)) return;
  event.preventDefault();
  const target = event.target as HTMLElement;
  const box = target.getBoundingClientRect();
  target.dispatchEvent(
    new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: box.left + box.width / 2,
      clientY: box.top + box.height / 2,
    }),
  );
}

/** A right click, a long press or the keys on `children` open `menu`, made of `MenuItem`s. */
export function ContextMenu({
  menu,
  className,
  children,
}: {
  menu: ReactNode;
  /** Of the box around `children`. */
  className?: string;
  children: ReactNode;
}) {
  return (
    <BaseContextMenu.Root>
      <BaseContextMenu.Trigger className={className} onKeyDown={openOnKeys}>
        {children}
      </BaseContextMenu.Trigger>
      <BaseContextMenu.Portal>
        <BaseContextMenu.Positioner>
          <BaseContextMenu.Popup {...menuBox}>{menu}</BaseContextMenu.Popup>
        </BaseContextMenu.Positioner>
      </BaseContextMenu.Portal>
    </BaseContextMenu.Root>
  );
}
