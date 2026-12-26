// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ReactNode } from 'react';

/** The banner, the poster, the title and what can be done with the show. */
export function Header({
  title,
  art,
  banner,
  poster,
  color,
  children,
}: {
  title: ReactNode;
  art?: string;
  banner?: string;
  poster?: string;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  children: ReactNode;
}) {
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const shown = poster === failed ? undefined : poster;
  return (
    <header className="flex flex-col gap-4">
      {/* Above the text, not behind it: nothing is written on a picture. */}
      {banner && banner !== failed && (
        <div aria-hidden="true" className="h-40 overflow-hidden rounded-lg bg-surface-2">
          <img src={banner} alt="" className="size-full object-cover opacity-60" onError={() => setFailed(banner)} />
        </div>
      )}
      <div className="flex gap-6">
        {/* The heading already names the show, so neither the poster nor what stands for it is read. */}
        <div
          aria-hidden="true"
          className="flex aspect-2/3 w-37 shrink-0 items-center justify-center self-start overflow-hidden rounded-md bg-surface-3"
          style={shown ? { backgroundColor: color } : undefined}
        >
          {shown ? (
            <img src={shown} alt="" className="size-full object-cover" onError={() => setFailed(shown)} />
          ) : (
            art && <span className="line-clamp-4 p-3 text-center text-label wrap-anywhere">{art}</span>
          )}
        </div>
        <div className="flex min-w-0 flex-col items-start justify-end gap-3 wrap-anywhere">
          {title}
          {children}
        </div>
      </div>
    </header>
  );
}
