// SPDX-License-Identifier: GPL-3.0-or-later
import { use, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../api/bindings/AnilistId';
import type { PictureSource } from '../api/images';
import { CardPlace } from './cardRoom';
import { Picture } from './Picture';
import { ProgressBar } from './ui/ProgressBar';
import { Skeleton } from './ui/Skeleton';
import { Tooltip } from './ui/Tooltip';

/** Room for three lines, so that the cards of a row are as tall. */
const WORDS =
  'flex w-full flex-col px-1 pt-2 pb-1 min-h-[calc(3lh+--spacing(3))] text-caption controller:min-h-[calc(3lh+--spacing(5))]';

/** An episode on this computer, with a frame of it. It is as wide as its place. */
export function LandscapeCard({
  title,
  lang,
  number,
  episode,
  left,
  image,
  progress,
  show,
  onClick,
}: {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The number of the episode, which stands where there is no frame. */
  number: string;
  /** The line below the show: "Episode 7", or its title too. */
  episode: string;
  /** Such as "12 min left". */
  left?: string;
  image?: PictureSource;
  /** How far the episode was watched, from 0 to 1. */
  progress?: number;
  /** Which show it is, for what a controller does with it. */
  show?: AnilistId;
  onClick?: () => void;
}) {
  const { t, i18n } = useTranslation('a11y');
  const id = useId();
  const place = use(CardPlace);
  // The card is in the title's language; what the interface says on it is not.
  const own = lang && i18n.language;
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const shown = image?.src === failed ? undefined : image;

  return (
    <Tooltip label={`${title}\n${episode}`}>
      <button
        type="button"
        data-show={show}
        onClick={onClick}
        tabIndex={place?.tabIndex}
        aria-labelledby={`${id}-title`}
        aria-describedby={left ? `${id}-episode ${id}-left` : `${id}-episode`}
        lang={lang}
        className="group flex w-full flex-col rounded-lg text-start text-text transition-[scale] duration-(--duration-base) ease-standard focus-visible:scale-(--focus-scale)"
      >
        <span className="relative block aspect-video w-full overflow-hidden rounded-lg bg-surface-3">
          {shown ? (
            <Picture
              image={shown}
              width={place?.width ?? { base: 80 }}
              className="size-full"
              onFail={() => setFailed(shown.src)}
            />
          ) : (
            // The line below says it in words.
            <span
              aria-hidden="true"
              className="flex size-full items-center justify-center p-3 text-title-lg text-text-secondary"
            >
              <span className="truncate">{number}</span>
            </span>
          )}
          {progress !== undefined && (
            <ProgressBar
              value={progress}
              label={t('watch_progress')}
              onPicture
              // Clear of the round corners, which would hide its ends.
              className="absolute inset-x-2 bottom-2 w-auto"
            />
          )}
        </span>
        <span className={WORDS}>
          <span id={`${id}-title`} className="truncate text-label group-hover:underline">
            {title}
          </span>
          <span id={`${id}-episode`} lang={own} className="truncate text-text-secondary">
            {episode}
          </span>
          {left && (
            <span id={`${id}-left`} lang={own} className="truncate text-text-muted">
              {left}
            </span>
          )}
        </span>
      </button>
    </Tooltip>
  );
}

export function LandscapeCardSkeleton() {
  return (
    <div className="w-full">
      <Skeleton className="aspect-video w-full rounded-lg" />
      <div className={WORDS}>
        <Skeleton className="mb-1 h-4 w-3/4" />
        <Skeleton className="h-3 w-1/2" />
      </div>
    </div>
  );
}
