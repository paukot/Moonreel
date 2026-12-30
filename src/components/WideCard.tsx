// SPDX-License-Identifier: GPL-3.0-or-later
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { PictureSource } from '../api/images';
import { Picture } from './Picture';
import { ProgressBar } from './ui/ProgressBar';
import { Skeleton } from './ui/Skeleton';
import { Tooltip } from './ui/Tooltip';

/** A show with its poster beside what is said about it: for one that is gone on with. */
export function WideCard({
  title,
  lang,
  facts,
  image,
  color,
  progress,
  onClick,
}: {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The line below it, such as "Episode 7, 12 min left". */
  facts: string;
  image?: PictureSource;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  /** How far the episode was watched, from 0 to 1. */
  progress?: number;
  onClick: () => void;
}) {
  const { t, i18n } = useTranslation('a11y');
  const id = useId();
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const shown = image?.src === failed ? undefined : image;

  return (
    <Tooltip label={title}>
      <button
        type="button"
        onClick={onClick}
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-facts`}
        lang={lang}
        className="flex h-full min-h-30 w-80 items-stretch overflow-hidden rounded-lg bg-surface-2 text-start text-text transition-[scale] duration-(--duration-base) ease-standard hover:bg-surface-3 focus-visible:scale-(--focus-scale) min-[2000px]:w-104 2xl:w-96"
      >
        {/* The title stands beside it, so neither the poster nor its place is read. */}
        <span
          aria-hidden="true"
          className="relative block w-20 shrink-0 bg-surface-3 2xl:w-24"
          style={shown ? { backgroundColor: color } : undefined}
        >
          {shown && (
            <Picture
              image={shown}
              width={{ base: 20, '2xl': 24 }}
              className="absolute inset-0 size-full"
              onFail={() => setFailed(shown.src)}
            />
          )}
        </span>
        <span className="flex min-w-0 flex-1 flex-col gap-1 p-3">
          <span id={`${id}-title`} className="line-clamp-2 text-label wrap-anywhere">
            {title}
          </span>
          {/* The card is in the title's language; what the interface says on it is not. */}
          <span
            id={`${id}-facts`}
            lang={lang && i18n.language}
            className="line-clamp-2 text-caption wrap-anywhere text-text-secondary"
          >
            {facts}
          </span>
          {progress !== undefined && <ProgressBar value={progress} label={t('watch_progress')} className="mt-auto" />}
        </span>
      </button>
    </Tooltip>
  );
}

export function WideCardSkeleton() {
  return <Skeleton className="h-30 w-80 shrink-0 rounded-lg min-[2000px]:w-104 2xl:w-96" />;
}
