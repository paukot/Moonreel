// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { ListContextMenu } from './ui/ContextMenu';
import { ListPreview } from './ui/ListPreview';
import { SharedTooltip } from './ui/Tooltip';

/** What the items of a list have between them, so that none is mounted with each: a tooltip, a menu and a preview. */
export function ListParts<T>({
  items,
  keyOf,
  menu,
  preview,
  onQuickView,
  children,
}: {
  items: readonly T[];
  keyOf: (item: T) => string;
  menu?: (item: T) => ReactNode;
  /** What an item holds back, for the pointer that rests on it and for a key. */
  preview?: (item: T) => ReactNode;
  /** Asked for by the key where there is no room for a preview. */
  onQuickView?: (item: T) => void;
  children: ReactNode;
}) {
  const list = preview ? (
    <ListPreview items={items} keyOf={keyOf} preview={preview} onQuickView={onQuickView}>
      {children}
    </ListPreview>
  ) : (
    children
  );
  return (
    <SharedTooltip>
      {menu ? (
        <ListContextMenu items={items} keyOf={keyOf} menu={menu}>
          {list}
        </ListContextMenu>
      ) : (
        list
      )}
    </SharedTooltip>
  );
}
