// SPDX-License-Identifier: GPL-3.0-or-later
import type { ReactElement, ReactNode } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { cn } from './cn';

export interface ListRowProps {
  children: ReactNode;
  /** Which show it is of, for what a controller does with it. */
  show?: AnilistId;
  onClick: () => void;
  /** The row's name, where its text alone does not do. */
  label?: string;
  /** A second line, below the first. */
  second?: ReactNode;
  selected?: boolean;
  /** Beside the row, such as its menu. */
  actions?: ReactNode;
  /** Puts something around the row without what is beside it, such as a context menu. */
  wrap?: (row: ReactElement) => ReactNode;
}

/** One entry of a list. The whole row is what is pressed. */
export function ListRow({ children, show, onClick, label, second, selected, actions, wrap }: ListRowProps) {
  const row = (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      aria-current={selected || undefined}
      className={cn(
        'flex min-h-11 w-full min-w-0 flex-col justify-center rounded-sm px-3 py-1 text-start text-text hover:bg-surface-3 controller:min-h-14',
        selected && 'bg-selected',
      )}
    >
      {children}
      {second && (
        <span className={cn('text-caption wrap-anywhere', selected ? 'text-text-secondary' : 'text-text-muted')}>
          {second}
        </span>
      )}
    </button>
  );
  return (
    <div data-show={show} className="flex w-full items-center gap-1">
      <div className="min-w-0 flex-1">{wrap ? wrap(row) : row}</div>
      {actions}
    </div>
  );
}
