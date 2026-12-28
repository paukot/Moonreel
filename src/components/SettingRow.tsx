// SPDX-License-Identifier: GPL-3.0-or-later
import { CircleAlert } from 'lucide-react';
import { useContext, useId, type ReactNode } from 'react';
import { GroupNote } from './groupNote';
import { cn } from './ui/cn';

/** What ties a control to the words of its row. */
export interface Tied {
  id: string;
  'aria-labelledby': string;
  'aria-describedby': string | undefined;
}

/**
 * A setting: what it is called and does, its control, and below them why a value was refused. It is
 * a row of a `SettingGroup`.
 */
export function SettingRow({
  label,
  help,
  error,
  stacked,
  children,
}: {
  label: string;
  help?: ReactNode;
  error?: string;
  /** For a control that needs the whole width, below the words. */
  stacked?: boolean;
  children: (tied: Tied) => ReactNode;
}) {
  const id = useId();
  const note = useContext(GroupNote);
  const tied: Tied = {
    id: `${id}control`,
    'aria-labelledby': `${id}label`,
    'aria-describedby': [help && `${id}help`, note, error && `${id}error`].filter(Boolean).join(' ') || undefined,
  };
  return (
    <li className={cn('flex gap-x-4 gap-y-2 px-5 py-3.5', stacked ? 'flex-col' : 'flex-wrap items-center')}>
      <div className={cn('flex flex-col gap-0.5 wrap-anywhere', !stacked && 'min-w-60 flex-1')}>
        <label id={tied['aria-labelledby']} htmlFor={tied.id} className="block text-body font-medium text-text">
          {label}
        </label>
        {help && (
          <p id={`${id}help`} className="text-caption text-text-secondary">
            {help}
          </p>
        )}
      </div>
      {children(tied)}
      {error && (
        <p id={`${id}error`} role="alert" className="flex w-full items-center gap-1 text-caption text-danger">
          <CircleAlert className="size-4" />
          {error}
        </p>
      )}
    </li>
  );
}
