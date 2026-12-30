// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ReactNode } from 'react';
import type { PictureSource } from '../../api/images';
import { ArtBehind, ON_ART } from '../../components/ArtBehind';
import { Picture } from '../../components/Picture';
import { cn } from '../../components/ui/cn';

/** The top of a show page: what it is on its wide picture, or beside its poster where it has none. */
export function Header({
  banner,
  poster,
  color,
  words,
  actions,
}: {
  banner?: PictureSource;
  poster?: PictureSource;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  /** Told whether a picture is behind them, as are the actions. */
  words: (onPicture: boolean) => ReactNode;
  actions: (onPicture: boolean) => ReactNode;
}) {
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const usable = (image?: PictureSource) => (image && !failed.has(image.src) ? image : undefined);
  const fail = (image: PictureSource) => setFailed((before) => new Set(before).add(image.src));
  const wide = usable(banner);
  const cover = usable(poster);

  return (
    <header className={cn('relative', wide && ON_ART)}>
      {wide && <ArtBehind image={wide} onFail={() => fail(wide)} />}
      <div className={cn('flex items-end gap-6', wide && 'min-h-(--billboard-height)')}>
        {!wide && cover && (
          // The heading names the show, so its poster is not read.
          <div
            aria-hidden="true"
            className="hidden aspect-2/3 w-37 shrink-0 self-start overflow-hidden rounded-lg bg-surface-3 @sm:block @lg:w-52"
            style={{ backgroundColor: color }}
          >
            <Picture image={cover} width={{ base: 37, wide: 52 }} className="size-full" onFail={() => fail(cover)} />
          </div>
        )}
        <div className="flex w-full max-w-168 min-w-0 flex-col items-start gap-4 wrap-anywhere">
          <div className="flex w-full flex-col items-start gap-2">{words(!!wide)}</div>
          <div className="flex flex-wrap items-center gap-3">{actions(!!wide)}</div>
        </div>
      </div>
    </header>
  );
}
