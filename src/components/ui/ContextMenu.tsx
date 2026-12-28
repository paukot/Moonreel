// SPDX-License-Identifier: GPL-3.0-or-later
import { ContextMenu as BaseContextMenu } from '@base-ui/react/context-menu';
import type { KeyboardEvent, ReactNode, SyntheticEvent } from 'react';
import { menuBox, menuBoxInstant } from './menuBox';
import { useMenuOpen, type Subject } from './useMenuOpen';

/** Whether it comes from a menu or dialog of something within, which is drawn elsewhere. */
const fromElsewhere = ({ currentTarget, target }: SyntheticEvent) => !currentTarget.contains(target as Node);

function leaveElsewhere(event: SyntheticEvent & { preventBaseUIHandler: () => void }) {
  if (fromElsewhere(event)) event.preventBaseUIHandler();
}

/**
 * Shift+F10 and the Menu key open the menu at what has the focus. Not every web view sends the
 * event itself, and where it does it names no useful place, so the key is turned into one.
 */
function openOnKeys(event: KeyboardEvent) {
  if (fromElsewhere(event)) return;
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
  subject,
  instant = false,
  className,
  children,
}: {
  menu: ReactNode;
  /** What the menu acts on, where that can change while it is open. */
  subject?: Subject;
  /** Opens and closes without any fade animation. */
  instant?: boolean;
  /** Of the box around `children`. */
  className?: string;
  children: ReactNode;
}) {
  const popupProps = instant ? menuBoxInstant : menuBox;
  return (
    <BaseContextMenu.Root {...useMenuOpen(subject)}>
      <BaseContextMenu.Trigger
        className={className}
        onKeyDown={openOnKeys}
        onContextMenu={leaveElsewhere}
        onTouchStart={leaveElsewhere}
      >
        {children}
      </BaseContextMenu.Trigger>
      <BaseContextMenu.Portal>
        <BaseContextMenu.Positioner>
          <BaseContextMenu.Popup {...popupProps}>{menu}</BaseContextMenu.Popup>
        </BaseContextMenu.Positioner>
      </BaseContextMenu.Portal>
    </BaseContextMenu.Root>
  );
}
