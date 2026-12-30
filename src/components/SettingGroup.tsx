// SPDX-License-Identifier: GPL-3.0-or-later
import { useId, type ComponentProps, type ReactNode } from 'react';
import { GroupNote } from './groupNote';
import { cn } from './ui/cn';

/** Settings that belong together, in one card, apart by the padding of its rows. */
export function SettingGroup({
  title,
  note,
  action,
  tone = 'default',
  className,
  children,
  ...list
}: Omit<ComponentProps<'ul'>, 'title'> & {
  title?: string;
  /** What holds for every row, said once, such as from when a change counts. */
  note?: ReactNode;
  /** Optional button or status badge aligned to the right of the group title. */
  action?: ReactNode;
  tone?: 'default' | 'danger';
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section aria-labelledby={title ? `${id}title` : undefined} className="flex flex-col gap-2.5">
      {(title || action) && (
        <div className="flex flex-wrap items-center justify-between gap-2 px-0.5">
          {title && (
            <h3 id={`${id}title`} className={cn('text-heading wrap-anywhere', tone === 'danger' && 'text-danger')}>
              {title}
            </h3>
          )}
          {action}
        </div>
      )}
      {note && (
        <p id={`${id}note`} className="px-0.5 text-caption wrap-anywhere text-text-secondary">
          {note}
        </p>
      )}
      <GroupNote value={note ? `${id}note` : undefined}>
        <ul
          {...list}
          className={cn(
            'flex flex-col rounded-md bg-surface-2',
            tone === 'danger' ? 'border border-danger/35' : 'light:border light:border-border',
            className,
          )}
        >
          {children}
        </ul>
      </GroupNote>
    </section>
  );
}
