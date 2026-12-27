// SPDX-License-Identifier: GPL-3.0-or-later
import { useId, type ComponentProps, type ReactNode } from 'react';
import { GroupNote } from './groupNote';
import { cn } from './ui/cn';

/** Settings that belong together, in one card with a hairline between them. */
export function SettingGroup({
  title,
  note,
  className,
  children,
  ...list
}: Omit<ComponentProps<'ul'>, 'title'> & {
  title?: string;
  /** What holds for every row, said once, such as from when a change counts. */
  note?: ReactNode;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section aria-labelledby={title ? `${id}title` : undefined} className="flex flex-col gap-2">
      {title && (
        <h3 id={`${id}title`} className="text-heading wrap-anywhere">
          {title}
        </h3>
      )}
      {note && (
        <p id={`${id}note`} className="wrap-anywhere text-text-secondary">
          {note}
        </p>
      )}
      <GroupNote value={note ? `${id}note` : undefined}>
        <ul
          {...list}
          className={cn(
            'flex flex-col divide-y divide-border rounded-lg bg-surface-2 light:border light:border-border',
            className,
          )}
        >
          {children}
        </ul>
      </GroupNote>
    </section>
  );
}
