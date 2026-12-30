// SPDX-License-Identifier: GPL-3.0-or-later
import { ChevronLeft, ChevronRight, Info, Play } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { PictureSource } from '../api/images';
import { BehindBar } from './BehindBar';
import { Facts } from './Facts';
import { Picture } from './Picture';
import { Button } from './ui/Button';
import { cn } from './ui/cn';
import { IconButton } from './ui/IconButton';
import { Skeleton } from './ui/Skeleton';
import { Tooltip } from './ui/Tooltip';

/**
 * As tall with a picture as without, so that what is below keeps its place. What is in it stands on
 * its lower edge, and only the title moves up for a longer text.
 */
const ROOM =
  'relative flex min-h-(--billboard-height) flex-col justify-end gap-4 pb-4 @sm:flex-row @sm:items-end @sm:justify-start @sm:gap-6';
const WORDS = 'flex w-full max-w-168 min-w-0 flex-col items-start gap-4 @sm:flex-1 @sm:shrink-0';
/** After the words, where there is room left for it. */
const POSTER = 'hidden aspect-2/3 h-[calc(var(--billboard-height)*0.8)] shrink-0 rounded-lg @md:block';

export interface BillboardProps {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The wide picture, or else the poster beside the words. */
  banner?: PictureSource;
  poster?: PictureSource;
  /** AniList's colour of the poster, behind it. */
  color?: string;
  facts: readonly string[];
  synopsis?: string;
  /** The one gold button of the screen. `plays` for one that starts an episode. */
  action: { label: string; plays: boolean; onClick: () => void };
  /** Opens the quick view. */
  onMore: () => void;
  /** The button of the user's lists: a `WatchlistButton`. */
  list: ReactNode;
  /** The titles of all shows it can turn to, and which one this is. */
  shows: readonly string[];
  at: number;
  onTurn: (at: number) => void;
}

/** One show at the top of a screen, out of a few. It changes only when it is asked to. */
export function Billboard({
  title,
  lang,
  banner,
  poster,
  color,
  facts,
  synopsis,
  action,
  onMore,
  list,
  shows,
  at,
  onTurn,
}: BillboardProps) {
  const { t } = useTranslation('show');
  const heading = useId();
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const usable = (image?: PictureSource) => (image && !failed.has(image.src) ? image : undefined);
  const fail = (image: PictureSource) => setFailed((before) => new Set(before).add(image.src));
  const wide = usable(banner);
  const cover = wide ? undefined : usable(poster);

  return (
    <section aria-labelledby={heading} className="relative">
      {wide && (
        // The heading names the show, so neither picture is read.
        <div
          aria-hidden="true"
          // The padding of the screen is taken back, and is given to the wash.
          className="absolute -inset-x-(--page-padding) -top-(--page-top) -bottom-8 -z-1 overflow-hidden"
        >
          {/* A line shows where see-through edges meet within a pixel of the screen, as they do at a
              display scale of 125 %. So the picture and the wash end where the lower fade is all
              canvas, and the wash is one element: at its full strength as far as text can reach, and
              only then thinner. */}
          <Picture
            image={wide}
            width="window"
            first
            className="absolute inset-x-0 top-0 h-[calc(100%-(--spacing(0.5)))] w-full"
            onFail={() => fail(wide)}
          />
          <div className="absolute start-0 top-0 bottom-0.5 box-content w-full max-w-168 bg-linear-to-r from-wash from-[calc(100%-(--spacing(80)))] to-transparent ps-(--page-padding) pe-80" />
          <div className="absolute inset-x-0 bottom-0 h-12 bg-linear-to-t from-canvas from-8% to-transparent" />
          <BehindBar />
        </div>
      )}
      {/* White on the wash in both themes, and so is the ring of what has the focus. */}
      <div className={cn(ROOM, wide && 'text-on-video [--color-focus:var(--color-on-video)]')}>
        <div className={cn(WORDS, 'wrap-anywhere')}>
          <div className="flex w-full flex-col gap-2">
            {/* Told when another show was asked for. The focus stays on the button that did it. */}
            <div aria-live="polite">
              <Tooltip label={title}>
                <h2 id={heading} lang={lang} className="-mb-1 line-clamp-2 w-fit pb-1 text-display-lg">
                  {title}
                </h2>
              </Tooltip>
            </div>
            {facts.length > 0 && (
              <p className={cn('flex flex-wrap *:max-w-full *:truncate', !wide && 'text-text-secondary')}>
                <Facts facts={facts} />
              </p>
            )}
            {synopsis && (
              // AniList writes it in English.
              <p lang="en" className="line-clamp-2 max-w-prose text-body-lg @sm:line-clamp-3">
                {synopsis}
              </p>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <Button variant="primary" size="lg" icon={action.plays && <Play />} onClick={action.onClick}>
              {action.label}
            </Button>
            <Button icon={<Info />} onClick={onMore}>
              {t('more_info')}
            </Button>
            {list}
          </div>
        </div>
        {cover && (
          <div
            aria-hidden="true"
            className={cn(POSTER, 'ms-auto overflow-hidden bg-surface-3')}
            style={{ backgroundColor: color }}
          >
            <Picture image={cover} width={{ base: 80 }} className="size-full" onFail={() => fail(cover)} />
          </div>
        )}
        {shows.length > 1 && (
          <Turning
            shows={shows}
            at={at}
            onTurn={onTurn}
            onPicture={!!wide}
            className={cover ? '@max-md:ms-auto' : 'ms-auto'}
          />
        )}
      </div>
    </section>
  );
}

function Turning({
  shows,
  at,
  onTurn,
  onPicture,
  className,
}: Pick<BillboardProps, 'shows' | 'at' | 'onTurn'> & { onPicture: boolean; className: string }) {
  const { t } = useTranslation('home');
  const variant = onPicture ? 'on-video' : 'ghost';
  const step = (by: number) => () => onTurn((at + by + shows.length) % shows.length);
  return (
    <div className={cn('flex shrink-0 items-center gap-1', className)}>
      <IconButton label={t('billboard.previous')} icon={<ChevronLeft />} variant={variant} onClick={step(-1)} />
      {/* For the pointer, which has no need of the two buttons: a key has them, and a press gives
          these no focus that would be lost to it. */}
      <div className={cn('flex rounded-full px-2 controller:hidden', onPicture && 'bg-video/40')}>
        {shows.map((show, one) => (
          <Tooltip key={one} label={show}>
            <button
              type="button"
              tabIndex={-1}
              aria-label={show}
              aria-current={one === at || undefined}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => onTurn(one)}
              className="flex h-9 min-w-6 items-center justify-center"
            >
              {/* The current one is longer, and not only brighter. */}
              <span
                className={cn(
                  'h-1 rounded-full',
                  one === at ? 'w-6' : 'w-3',
                  one === at
                    ? onPicture
                      ? 'bg-on-video'
                      : 'bg-text-secondary'
                    : onPicture
                      ? 'bg-on-video/50'
                      : 'bg-track',
                )}
              />
            </button>
          </Tooltip>
        ))}
      </div>
      <IconButton label={t('billboard.next')} icon={<ChevronRight />} variant={variant} onClick={step(1)} />
    </div>
  );
}

/** Keeps the room while it is not known yet which show it will be. */
export function BillboardSkeleton() {
  return (
    <div className={ROOM}>
      <div className={WORDS}>
        <Skeleton className="h-10 w-80 max-w-full" />
        <Skeleton className="h-16 w-full" />
        <Skeleton className="h-12 w-48 rounded-full" />
      </div>
    </div>
  );
}
