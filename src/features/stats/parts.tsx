// SPDX-License-Identifier: GPL-3.0-or-later
// What the pages with numbers are made of.
import { useId, type ReactNode } from 'react';

/** One number with its name, inside a `dl`. */
export function Total({ name, value, note }: { name: string; value: string; note?: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 rounded-md bg-surface-2 p-4 light:border light:border-border">
      <dt className="text-label text-text-secondary">{name}</dt>
      <dd className="text-title-lg wrap-anywhere tabular-nums">{value}</dd>
      {note && <dd className="text-caption text-text-muted">{note}</dd>}
    </div>
  );
}

export function Part({
  title,
  note,
  level = 2,
  children,
}: {
  title: string;
  note?: string;
  /** 3 for a part of a part. */
  level?: 2 | 3;
  children: ReactNode;
}) {
  const id = useId();
  const Heading = `h${level}` as const;
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-4">
      <div>
        <Heading id={id} className={level === 2 ? 'text-heading' : 'text-label'}>
          {title}
        </Heading>
        {note && <p className="text-caption text-text-muted">{note}</p>}
      </div>
      {children}
    </section>
  );
}
