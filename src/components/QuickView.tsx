// SPDX-License-Identifier: GPL-3.0-or-later
import { Play } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { PictureSource } from '../api/images';
import { Facts } from './Facts';
import { LoadError } from './LoadError';
import { Picture } from './Picture';
import { Button } from './ui/Button';
import { Dialog } from './ui/Dialog';
import { Skeleton } from './ui/Skeleton';
import { Waiting } from './Waiting';

export interface QuickViewProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Where the focus goes on closing, for one whose opener may be gone by then. */
  returnFocus?: () => HTMLElement | null;
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The wide picture, or else the poster beside the title. */
  banner?: PictureSource;
  poster?: PictureSource;
  /** AniList's colour of the poster, behind it. */
  color?: string;
  /** Nothing while they are not known yet. */
  facts?: readonly string[];
  genres?: readonly string[];
  /** Null where there is none, and nothing while it is not known yet. */
  synopsis?: string | null;
  /** Why the show could not be read. What is known of it stays. */
  failed?: { error: unknown; onRetry: () => void; busy?: boolean };
  /** Left out where there is nothing to play. `label` says which episode, and whether it goes on. */
  play?: { label: string; onClick: () => void };
  /** The button of the user's lists: a `WatchlistButton`. */
  list: ReactNode;
  /** The first episodes on disk, as `EpisodeRow`s, and how many there are in all. */
  episodes?: { said: string; rows: ReactNode };
  /** Goes to the page of the show. */
  onOpenPage: () => void;
}

/** A show in a dialog, so that whoever looks around keeps the place they are at. */
export function QuickView({
  open,
  onOpenChange,
  returnFocus,
  title,
  lang,
  banner,
  poster,
  color,
  facts,
  genres,
  synopsis,
  failed,
  play,
  list,
  episodes,
  onOpenPage,
}: QuickViewProps) {
  const { t } = useTranslation('show');
  // The addresses that failed, so that a new one is tried and no old one again.
  const [bad, setBad] = useState<ReadonlySet<string>>(new Set());
  const usable = (image?: PictureSource) => (image && !bad.has(image.src) ? image : undefined);
  const wide = usable(banner);
  const cover = wide ? undefined : usable(poster);
  const image = wide ?? cover;

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      returnFocus={returnFocus}
      title={title}
      titleLang={lang}
      clampTitle
      long
      focusPrimary
      art={
        image && (
          <span className="absolute inset-0 bg-surface-3" style={cover && { backgroundColor: color }}>
            {/* What is beside a poster is as dark in the light theme, where the title is white too. */}
            {cover && <span className="absolute inset-0 bg-wash" />}
            <Picture
              key={image.src}
              image={image}
              width={cover ? { base: 37 } : { base: 160 }}
              // A poster stands whole at the end of the room, and the title before it.
              className={cover ? 'absolute inset-y-0 end-0 h-full' : 'size-full'}
              onFail={() => setBad((before) => new Set(before).add(image.src))}
            />
          </span>
        )
      }
      actions={
        <>
          <Button
            variant={play ? 'secondary' : 'primary'}
            className={play ? undefined : 'order-last'}
            onClick={onOpenPage}
          >
            {t('open_page')}
          </Button>
          {list}
          {play && (
            <Button variant="primary" icon={<Play />} onClick={play.onClick}>
              {play.label}
            </Button>
          )}
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {facts && (
          <p className="flex flex-wrap text-text-secondary *:max-w-full *:truncate">
            <Facts facts={facts} />
          </p>
        )}
        {genres && genres.length > 0 && (
          // AniList's words, which are English.
          <p lang="en" className="flex flex-wrap text-caption text-text-muted">
            <Facts facts={genres} />
          </p>
        )}
        {synopsis && (
          // AniList writes it in English.
          <p lang="en" className="wrap-anywhere whitespace-pre-line">
            {synopsis}
          </p>
        )}
        {failed ? (
          <LoadError
            error={failed.error}
            onAction={failed.onRetry}
            busy={failed.busy}
            onLeave={() => onOpenChange(false)}
          />
        ) : (
          synopsis === undefined && (
            <Waiting on="anilist">
              {!facts && <Skeleton className="h-5 w-1/2" />}
              <Skeleton className="h-15 w-full" />
            </Waiting>
          )
        )}
        {episodes && (
          <section className="flex flex-col gap-2">
            <h3 className="flex flex-wrap items-baseline gap-x-3 text-heading">
              {t('meta.local_files')} <span className="text-caption text-text-muted">{episodes.said}</span>
            </h3>
            <div>{episodes.rows}</div>
          </section>
        )}
      </div>
    </Dialog>
  );
}
