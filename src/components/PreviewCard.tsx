// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, HardDrive, Info, Play, Plus } from 'lucide-react';
import { use, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryStatus } from '../api/bindings/LibraryStatus';
import type { PictureSource } from '../api/images';
import { LIST_STATUSES } from '../features/show/facts';
import { Facts } from './Facts';
import { Picture } from './Picture';
import { cn } from './ui/cn';
import { IconButton } from './ui/IconButton';
import { Menu } from './ui/Menu';
import { Preview } from './ui/previewStore';
import { Skeleton } from './ui/Skeleton';
import { ListStatuses } from './WatchlistButton';

export interface PreviewCardProps {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The wide picture, or else the poster beside the buttons. */
  banner?: PictureSource;
  poster?: PictureSource;
  /** AniList's colour of the poster, behind it. */
  color?: string;
  /** Such as the format, the year, the episodes and the score. Nothing while they are not known yet. */
  facts?: readonly string[];
  genres?: readonly string[];
  /** Such as "12 episodes on disk". */
  onDisk?: string;
  /** Null where there is none. */
  synopsis?: string | null;
  /** Left out where there is nothing to play. `label` says which episode, and whether it goes on. */
  play?: { label: string; onClick: () => void };
  /** The list the show is on. */
  status: LibraryStatus | null;
  onStatus: (status: LibraryStatus) => void;
  /** The heart, for an account that has some. */
  favourite?: ReactNode;
  /** Opens the quick view. */
  onMore: () => void;
  /** What a press on the card does. */
  onOpen: () => void;
}

/** What a card holds back, drawn in the preview of a list (`ListParts`). */
export function PreviewCard({
  title,
  lang,
  banner,
  poster,
  color,
  facts,
  genres,
  onDisk,
  synopsis,
  play,
  status,
  onStatus,
  favourite,
  onMore,
  onOpen,
}: PreviewCardProps) {
  const { t } = useTranslation(['show', 'common']);
  const { titleId, close } = use(Preview);
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const usable = (image?: PictureSource) => (image && !failed.has(image.src) ? image : undefined);
  const wide = usable(banner);
  const cover = wide ? undefined : usable(poster);
  const image = wide ?? cover;
  /** The preview makes way for what the press leads to. */
  const leavingFor = (act: () => void) => () => {
    close();
    act();
  };

  return (
    <div className="relative flex flex-col">
      <div className="relative flex h-28 items-end bg-surface-3" style={cover && { backgroundColor: color }}>
        {image && (
          // The title below names the show, so neither picture is read.
          <span aria-hidden="true" className={cover ? 'h-full w-19 shrink-0' : 'absolute inset-0'}>
            <Picture
              key={image.src}
              image={image}
              width={cover ? { base: 19 } : { base: 120 }}
              className="size-full"
              onFail={() => setFailed((before) => new Set(before).add(image.src))}
            />
          </span>
        )}
        <div
          className={cn(
            'relative z-1 flex w-full gap-2 p-3 [--color-focus:var(--color-on-video)]',
            image && 'bg-linear-to-t from-wash to-transparent',
            cover && 'h-full items-end bg-wash',
          )}
        >
          {play && (
            <IconButton label={play.label} icon={<Play />} variant="on-video" onClick={leavingFor(play.onClick)} />
          )}
          <Menu
            trigger={
              <IconButton
                label={status ? t(LIST_STATUSES[status]) : t('watchlist.add')}
                icon={status ? <Bookmark /> : <Plus />}
                variant="on-video"
              />
            }
          >
            <ListStatuses status={status} onStatus={onStatus} />
          </Menu>
          {favourite}
          <IconButton label={t('more_info')} icon={<Info />} variant="on-video" onClick={leavingFor(onMore)} />
        </div>
      </div>
      <div className="flex flex-col gap-2 p-4">
        {/* The preview lies over its card, so a press beside the buttons is one on the card. */}
        <button
          type="button"
          id={titleId}
          lang={lang}
          onClick={leavingFor(onOpen)}
          className="rounded-sm text-start text-heading after:absolute after:inset-0 hover:underline"
        >
          {/* WebKit does not clamp a button itself. */}
          <span className="line-clamp-2 wrap-anywhere">{title}</span>
        </button>
        {facts ? (
          <p className="flex flex-wrap text-caption text-text-secondary *:max-w-full *:truncate">
            <Facts facts={facts} />
          </p>
        ) : (
          <Skeleton className="h-4 w-3/4" />
        )}
        {genres && genres.length > 0 && (
          <p className="flex h-4 flex-wrap overflow-hidden text-caption text-text-muted">
            <Facts facts={genres} />
          </p>
        )}
        {onDisk && (
          <p className="flex items-center gap-1 text-caption">
            <HardDrive className="size-4" />
            <span className="min-w-0 truncate">{onDisk}</span>
          </p>
        )}
        {synopsis && (
          // AniList writes it in English.
          <p lang="en" className="line-clamp-2 wrap-anywhere text-text-secondary">
            {synopsis}
          </p>
        )}
        {synopsis === undefined && !facts && <Skeleton className="h-8 w-full" />}
      </div>
    </div>
  );
}
