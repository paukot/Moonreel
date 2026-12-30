// SPDX-License-Identifier: GPL-3.0-or-later
import { ContextMenu as BaseContextMenu } from '@base-ui/react/context-menu';
import { Fragment, useRef, useState, type KeyboardEvent, type ReactNode, type SyntheticEvent } from 'react';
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
        data-nav-menu=""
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

/**
 * One menu for a whole list, which opens for the item it is asked on. The items stand in `children`
 * with their place in `aria-posinset`.
 */
export function ListContextMenu<T>({
  items,
  keyOf,
  menu,
  children,
}: {
  items: readonly T[];
  keyOf: (item: T) => string;
  menu: (item: T) => ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  // Kept while the menu closes, and until it opens for another.
  const [shown, setShown] = useState<T>();
  const asked = useRef<T>(undefined);
  const list = useRef<HTMLDivElement>(null);
  const opener = useRef<Element>(null);
  /** Where the item stood, counted from one. */
  const place = useRef(0);
  const key = shown === undefined ? undefined : keyOf(shown);
  const current = items.find((item) => keyOf(item) === key);
  // With its item gone, a press would do something to what is no longer there.
  if (open && current === undefined) setOpen(false);

  const ask = (event: SyntheticEvent & { preventBaseUIHandler: () => void }) => {
    const at = Number((event.target as Element).closest('[aria-posinset]')?.getAttribute('aria-posinset'));
    const item = fromElsewhere(event) ? undefined : items[at - 1];
    if (item === undefined) return event.preventBaseUIHandler();
    asked.current = item;
    opener.current = (event.target as Element).closest('a, button');
    place.current = at;
  };

  /** What opened it, else what stands there now, unless a dialog has the focus by then. */
  const focusAfter = () => {
    const focused = document.activeElement;
    if (focused !== document.body && !focused?.closest('[role="menu"]')) return false;
    if (current !== undefined && opener.current?.isConnected) return opener.current as HTMLElement;
    const at = Math.min(place.current, items.length);
    return list.current?.querySelector<HTMLElement>(`[aria-posinset="${at}"] :is(a, button)`) ?? true;
  };

  return (
    <BaseContextMenu.Root
      open={open}
      onOpenChange={(next) => {
        if (next) setShown(() => asked.current);
        setOpen(next);
      }}
    >
      <BaseContextMenu.Trigger
        ref={list}
        data-nav-menu="items"
        onKeyDown={openOnKeys}
        onContextMenu={ask}
        onTouchStart={ask}
      >
        {children}
      </BaseContextMenu.Trigger>
      <BaseContextMenu.Portal>
        <BaseContextMenu.Positioner>
          <BaseContextMenu.Popup {...menuBox} finalFocus={focusAfter}>
            {shown !== undefined && <Fragment key={key}>{menu(current ?? shown)}</Fragment>}
          </BaseContextMenu.Popup>
        </BaseContextMenu.Positioner>
      </BaseContextMenu.Portal>
    </BaseContextMenu.Root>
  );
}
