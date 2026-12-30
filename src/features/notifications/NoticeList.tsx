// SPDX-License-Identifier: GPL-3.0-or-later
import type { UseQueryResult } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { Skeleton } from '../../components/ui/Skeleton';

/** Notifications of one kind, or why there are none to see. */
export function NoticeList<Item extends { id: number }>({
  id,
  label,
  asked,
  show,
  none,
  row,
}: {
  id?: string;
  label: string;
  asked: UseQueryResult<Item[]>;
  /** Which of them are listed. */
  show: (all: Item[]) => Item[];
  /** Stands where there are none at all. */
  none: ReactNode;
  row: (item: Item) => ReactNode;
}) {
  const error = useHeldError(asked);
  if (asked.data) {
    if (!asked.data.length) return none;
    return (
      <ul id={id} aria-label={label} className="-mx-3 flex flex-col">
        {show(asked.data).map((item) => (
          <li key={item.id}>{row(item)}</li>
        ))}
      </ul>
    );
  }
  if (error) return <LoadError error={error} busy={asked.isFetching} onAction={() => void asked.refetch()} />;
  return Array.from({ length: 3 }, (_, at) => <Skeleton key={at} className="h-14 w-full rounded-sm" />);
}
