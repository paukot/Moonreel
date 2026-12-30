// SPDX-License-Identifier: GPL-3.0-or-later
import { useId, type ReactNode } from 'react';

/** A part of a tab of the show page, under its name. */
export function Part({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-3">
      <h2 id={id} className="text-title">
        {title}
      </h2>
      {children}
    </section>
  );
}
