// SPDX-License-Identifier: GPL-3.0-or-later
// Somebody, or a character, with a portrait and what they are here.
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { anilistPicture } from '../api/images';
import { titleLang } from '../features/show/facts';
import { Avatar } from './ui/Avatar';
import { cn } from './ui/cn';

export function PersonLine({
  name,
  image,
  note,
  to,
  atEnd,
}: {
  /** Data, never translated. */
  name: string;
  image: string | null;
  note?: ReactNode;
  /** Their page, where they have one. */
  to?: string;
  /** Turned round, for the second of two in a row. */
  atEnd?: boolean;
}) {
  const look = cn('flex min-w-0 flex-1 items-center gap-3 rounded-lg p-3', atEnd && 'flex-row-reverse text-end');
  const inside = (
    <>
      <Avatar name={name} image={anilistPicture(image)?.src} size="md" className="size-12" />
      <span className="min-w-0">
        <span lang={titleLang(name)} className="block text-label wrap-anywhere">
          {name}
        </span>
        {note && <span className="block text-caption wrap-anywhere text-text-muted">{note}</span>}
      </span>
    </>
  );
  return to ? (
    <Link to={to} className={cn(look, 'text-text hover:bg-surface-3')}>
      {inside}
    </Link>
  ) : (
    <div className={look}>{inside}</div>
  );
}
