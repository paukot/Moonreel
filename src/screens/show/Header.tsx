// SPDX-License-Identifier: GPL-3.0-or-later
import { useState, type ReactNode } from 'react';
import type { PictureSource } from '../../api/images';
import { BehindBar } from '../../components/BehindBar';
import { Picture } from '../../components/Picture';
import { cn } from '../../components/ui/cn';

/**
 * AniList-inspired show overview header: full-bleed top banner fading into the canvas,
 * followed by a two-column header band with an overlapping cover poster + primary actions
 * on the left and title + synopsis on the right.
 */
export function Header({
  art,
  banner,
  poster,
  color,
  words,
  actions,
  synopsis,
}: {
  art?: string;
  banner?: PictureSource;
  poster?: PictureSource;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  /** Told whether a picture is behind them, as are the actions. */
  words: (onPicture: boolean) => ReactNode;
  actions: (onPicture: boolean) => ReactNode;
  synopsis?: ReactNode;
}) {
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const fail = (address: string) => setFailed((before) => new Set(before).add(address));
  const usable = (image: PictureSource | undefined) => (image && !failed.has(image.src) ? image : undefined);
  const wide = usable(banner);
  const shown = usable(poster);

  return (
    <header className="flex flex-col">
      {wide && (
        <div
          aria-hidden="true"
          className="relative -mx-(--page-padding) -mt-(--page-top) h-52 overflow-hidden bg-surface-2 sm:h-64 xl:h-80 2xl:h-96"
        >
          <Picture image={wide} width="window" className="size-full" onFail={() => fail(wide.src)} />
          <div className="absolute inset-x-0 bottom-0 h-28 bg-linear-to-t from-canvas via-canvas/55 to-transparent" />
          <BehindBar />
        </div>
      )}

      <div
        className={cn(
          'grid grid-cols-1 gap-6 rounded-xl bg-surface-1/70 p-4 sm:p-5 lg:grid-cols-[14rem_minmax(0,1fr)] xl:grid-cols-[15.5rem_minmax(0,1fr)] 2xl:grid-cols-[17.5rem_minmax(0,1fr)] 2xl:gap-8 2xl:p-6',
          wide && 'mt-2',
        )}
      >
        <div className="flex flex-col gap-3">
          {/* The heading already names the show, so neither the poster nor what stands for it is read. */}
          <div
            aria-hidden="true"
            className={cn(
              'relative z-1 flex aspect-2/3 w-37 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-surface-3 text-text shadow-raised sm:w-44 lg:w-full',
              wide && '-mt-20 sm:-mt-24 lg:-mt-28 2xl:-mt-36',
            )}
            style={shown ? { backgroundColor: color } : undefined}
          >
            {shown ? (
              <Picture
                image={shown}
                // From `lg` on it fills its column of the grid.
                width={{ base: 37, sm: 44, lg: 56, xl: 62, '2xl': 70 }}
                className="size-full"
                onFail={() => fail(shown.src)}
              />
            ) : (
              art && <span className="line-clamp-4 p-3 text-center text-label wrap-anywhere">{art}</span>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2">{actions(false)}</div>
        </div>

        <div className="flex min-w-0 flex-col gap-3 wrap-anywhere">
          <div className="flex flex-col items-start gap-1.5">{words(false)}</div>
          {synopsis}
        </div>
      </div>
    </header>
  );
}
