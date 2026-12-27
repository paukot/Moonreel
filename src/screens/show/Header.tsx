// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ReactNode } from 'react';
import { ArtBackdrop } from '../../components/ArtBackdrop';

/**
 * The poster with what is known of the show beside it, and what can be done with it below, over the
 * wide picture. The words stand on the lower edge of the poster, so that the buttons stay where they
 * are when more is known, as long as the words are no taller than the poster. A long title is not
 * cut for that: its own page is where the whole of it is read. The column is as wide without a
 * picture as over one.
 */
export function Header({
  art,
  banner,
  poster,
  color,
  words,
  actions,
}: {
  art?: string;
  banner?: string;
  poster?: string;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  /** Told whether a picture is behind them, as are the actions. */
  words: (onPicture: boolean) => ReactNode;
  actions: (onPicture: boolean) => ReactNode;
}) {
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const fail = (address: string) => setFailed((before) => new Set(before).add(address));
  const usable = (address: string | undefined) => (address && !failed.has(address) ? address : undefined);
  const wide = usable(banner);
  const shown = usable(poster);
  const onPicture = wide !== undefined;
  return (
    <header>
      <ArtBackdrop image={wide} onFail={() => wide && fail(wide)}>
        <div className="flex max-w-2xl flex-col gap-4">
          <div className="flex gap-6">
            {/* The heading already names the show, so neither the poster nor what stands for it is read. */}
            <div
              aria-hidden="true"
              className="flex aspect-2/3 w-37 shrink-0 items-center justify-center self-end overflow-hidden rounded-lg bg-surface-3 text-text"
              style={shown ? { backgroundColor: color } : undefined}
            >
              {shown ? (
                <img src={shown} alt="" className="size-full object-cover" onError={() => fail(shown)} />
              ) : (
                art && <span className="line-clamp-4 p-3 text-center text-label wrap-anywhere">{art}</span>
              )}
            </div>
            <div className="flex min-w-0 flex-1 flex-col items-start justify-end gap-2 wrap-anywhere">
              {words(onPicture)}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">{actions(onPicture)}</div>
        </div>
      </ArtBackdrop>
    </header>
  );
}
