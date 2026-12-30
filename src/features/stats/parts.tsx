// SPDX-License-Identifier: GPL-3.0-or-later
// What the pages with numbers are made of.
import { useId, type ReactNode } from 'react';

/** One number with its name, inside a `dl`. */
export function Total({ name, value, note }: { name: string; value: string; note?: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 rounded-lg bg-surface-2 p-4 light:border light:border-border">
      <dt className="text-label text-text-secondary">{name}</dt>
      <dd className="text-title-lg wrap-anywhere tabular-nums">{value}</dd>
      {note && <dd className="text-caption text-text-muted">{note}</dd>}
    </div>
  );
}

export function Part({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-4">
      <div>
        <h2 id={id} className="text-heading">
          {title}
        </h2>
        {note && <p className="text-caption text-text-muted">{note}</p>}
      </div>
      {children}
    </section>
  );
}
