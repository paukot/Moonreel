// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactNode } from 'react';
import { ListContextMenu } from './ui/ContextMenu';
import { SharedTooltip } from './ui/Tooltip';

/** What the items of a list have between them, so that none is mounted with each: a tooltip and a menu. */
export function ListParts<T>({
  items,
  keyOf,
  menu,
  children,
}: {
  items: readonly T[];
  keyOf: (item: T) => string;
  menu?: (item: T) => ReactNode;
  children: ReactNode;
}) {
  return (
    <SharedTooltip>
      {menu ? (
        <ListContextMenu items={items} keyOf={keyOf} menu={menu}>
          {children}
        </ListContextMenu>
      ) : (
        children
      )}
    </SharedTooltip>
  );
}
