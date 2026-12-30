// SPDX-License-Identifier: GPL-3.0-or-later
// The one show at the top of Home (docs/02, Home): the first that can be gone on with, else the
// first of this season that is not in Continue watching.
import { useQuery } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight, EllipsisVertical, HardDrive, Play } from 'lucide-react';
import { useId, useRef, useState, type ReactNode, type RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { commands } from '../../api/commands';
import { bannerOf, coverOf, type PictureSource } from '../../api/images';
import { ArtBackdrop } from '../../components/ArtBackdrop';
import { Picture } from '../../components/Picture';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { IconButton } from '../../components/ui/IconButton';
import { Menu } from '../../components/ui/Menu';
import { Skeleton } from '../../components/ui/Skeleton';
import { Tooltip } from '../../components/ui/Tooltip';
import { Waiting } from '../../components/Waiting';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';
import { useLocalAvailabilityMap } from '../local/queries';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { catalogQuery, showKey, showPath } from '../show/show';
import { CardMenu } from './CardMenu';
import { useContinuingShow } from './continuing';
import { opening } from './opening';

/**
 * Tall enough for two lines of title and two of story, with a picture or without. What is in it
 * stands on its lower edge: the button stays where it is when the story and the picture come, and
 * only the title moves up.
 */
const HEIGHT = 'min-h-54 controller:min-h-56';
const BOX = `@container ${HEIGHT}`;
const ROW = `flex items-end gap-6 ${HEIGHT}`;
/** As wide without a picture as over one, so that no line breaks anew. */
const WORDS = 'flex w-full max-w-168 shrink-0 flex-col items-start gap-4';
/** After the words, where there is room left for it. */
const POSTER = 'hidden aspect-2/3 w-36 shrink-0 @min-[52.5rem]:block';

export function FeaturedContinuing({ card }: { card: ContinueCard }) {
  const { t } = useTranslation('home');
  const navigate = useNavigate();
  const button = useRef<HTMLButtonElement>(null);
  const { id, info, title, episode, left, facts, start } = useContinuingShow(card);
  // The button names the episode where it plays it, and is not repeated.
  const note = !start
    ? facts
    : left !== undefined
      ? t('featured.left', { count: left })
      : card.new && t('featured.new');

  return (
    <Spotlight
      id={id}
      info={info}
      title={title}
      button={button}
      action={start ? t('featured.continue', { episode }) : t('menu.open')}
      icon={start && <Play />}
      note={note || undefined}
      onAction={start ?? (() => void navigate(showPath({ anilist: id })))}
      menu={<CardMenu show={id} episode={episode} onPlay={start} continuing />}
    />
  );
}

export function FeaturedShow({ info, controls }: { info: ShowInfo; controls?: ReactNode }) {
  const { t } = useTranslation('home');
  const navigate = useNavigate();
  const button = useRef<HTMLButtonElement>(null);
  const id = info.anilist_id;

  return (
    <Spotlight
      id={id}
      info={info}
      title={useNaming()(info, '')}
      button={button}
      action={t('menu.open')}
      onAction={() => void navigate(showPath({ anilist: id }))}
      menu={<CardMenu show={id} />}
      controls={controls}
    />
  );
}

/** Manual previous/next switcher for the Miruro-inspired Spotlight Hero (G69). */
export function SpotlightSwitcher({
  index,
  total,
  onPrev,
  onNext,
}: {
  index: number;
  total: number;
  onPrev: () => void;
  onNext: () => void;
}) {
  const { t } = useTranslation('local');
  if (total <= 1) return null;
  return (
    <div className="flex items-center gap-1">
      <IconButton label={t('discover.prev_page')} icon={<ChevronLeft />} variant="on-video" onClick={onPrev} />
      <span className="px-1 text-caption text-text-secondary tabular-nums">
        {t('spotlight_count', { current: index + 1, total })}
      </span>
      <IconButton label={t('discover.next_page')} icon={<ChevronRight />} variant="on-video" onClick={onNext} />
    </div>
  );
}

/**
 * AniList's lists have no story and no wide picture, so `listed` has them only where the show's
 * details are stored. Where those are missing or old, AniList is asked once. Nothing waits for them,
 * and where AniList is away the page says so elsewhere.
 */
function useDetails(id: AnilistId, listed: ShowInfo | null) {
  const show = { anilist: id };
  const query = catalogQuery(show);
  const { data } = useQuery(query);
  useCatalogRefresh({
    id: showKey(show),
    due: data?.stale === true,
    ask: () => commands.catalog_show(show, true),
    cached: query.queryKey,
  });
  return data?.info ?? listed;
}

function Spotlight({
  id,
  info: listed,
  title,
  button,
  action,
  icon,
  note,
  onAction,
  menu,
  controls,
}: {
  id: AnilistId;
  info: ShowInfo | null;
  title: string;
  button: RefObject<HTMLButtonElement | null>;
  action: string;
  icon?: ReactNode;
  /** Beside the button. */
  note?: string;
  onAction: () => void;
  menu: ReactNode;
  controls?: ReactNode;
}) {
  const { t } = useTranslation(['home', 'show', 'local']);
  const heading = useId();
  const info = useDetails(id, listed);
  const avail = useLocalAvailabilityMap().get(id)?.availability;
  // The addresses that failed, so that a new one is tried and no old one again.
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const fail = (address: string) => setFailed((before) => new Set(before).add(address));
  const usable = (image: PictureSource) => (failed.has(image.src) ? undefined : image);
  const banner = info?.banner ? usable(bannerOf(id)) : undefined;
  const poster = info?.poster ? usable(coverOf(id)) : undefined;
  const story = info?.synopsis && opening(info.synopsis);

  return (
    <section aria-labelledby={heading}>
      <ContextMenu menu={menu} subject={id}>
        <ArtBackdrop image={banner} onFail={() => banner && fail(banner.src)}>
          <div className={BOX}>
            <div className={ROW}>
              <div className={cn(WORDS, 'wrap-anywhere')}>
                <div className="flex flex-col gap-2">
                  {avail?.has_files && (
                    <div className="w-fit">
                      <Badge icon={<HardDrive />}>
                        {avail.movie_count > 0 && avail.episode_count === 0
                          ? t('local:badge.movie')
                          : avail.episode_count > 0
                            ? t('local:badge.episodes', { count: avail.episode_count })
                            : t('local:badge.on_disk')}
                      </Badge>
                    </div>
                  )}
                  <Tooltip label={title}>
                    <h2 id={heading} lang={titleLang(title)} className="line-clamp-2 text-display">
                      {title}
                    </h2>
                  </Tooltip>
                  {story && (
                    // AniList writes it in English.
                    <p lang="en" className="line-clamp-2 max-w-prose text-body-lg">
                      {story}
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                  <Button ref={button} variant="primary" size="lg" icon={icon} onClick={onAction}>
                    {action}
                  </Button>
                  <Menu
                    subject={id}
                    trigger={
                      <IconButton
                        label={t('show:more')}
                        icon={<EllipsisVertical />}
                        variant={banner ? 'on-video' : 'ghost'}
                      />
                    }
                  >
                    {menu}
                  </Menu>
                  {note && <p>{note}</p>}
                  {controls && <div className="ms-auto">{controls}</div>}
                </div>
              </div>
              {!banner && poster && (
                // The heading names the show, so its poster is not read.
                <div
                  aria-hidden="true"
                  className={cn(POSTER, 'overflow-hidden rounded-lg bg-surface-3')}
                  style={{ backgroundColor: info?.cover_color ?? undefined }}
                >
                  <Picture image={poster} width={{ base: 36 }} className="size-full" onFail={() => fail(poster.src)} />
                </div>
              )}
            </div>
          </div>
        </ArtBackdrop>
      </ContextMenu>
    </section>
  );
}

/** Keeps the room while it is not known yet which show it will be. */
export function FeaturedSkeleton({ on }: { on: 'anilist' | 'computer' }) {
  return (
    <div className={cn(BOX, 'box-content pb-4')}>
      <Waiting on={on}>
        <div className={ROW}>
          <div className={WORDS}>
            <Skeleton className="h-10 w-80" />
            <Skeleton className="h-6 w-96" />
            <Skeleton className="h-12 w-48 rounded-full" />
          </div>
          <Skeleton className={cn(POSTER, 'rounded-lg')} />
        </div>
      </Waiting>
    </div>
  );
}
