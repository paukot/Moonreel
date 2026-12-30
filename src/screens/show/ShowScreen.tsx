// SPDX-License-Identifier: GPL-3.0-or-later
// A show and its episodes (docs/02, Show page).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleHelp, HardDrive } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, useLocation, useNavigate, useNavigationType, useParams } from 'react-router';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { QueueItem } from '../../api/bindings/QueueItem';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { bannerOf, coverOf } from '../../api/images';
import { useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { ScoreDatesDialog } from '../../components/ScoreDatesDialog';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { EmptyState } from '../../components/ui/EmptyState';
import { Skeleton } from '../../components/ui/Skeleton';
import { useHeldError } from '../../components/useHeldError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Waiting } from '../../components/Waiting';
import { WatchlistButton } from '../../components/WatchlistButton';
import { WrongShowDialog } from '../../components/WrongShowDialog';
import { useCatalogRefresh } from '../../features/catalog/useCatalogRefresh';
import { showFilesQuery } from '../../features/local/queries';
import { play, playInOrder, type How, type Intent } from '../../features/player/play';
import { shuffled } from '../../features/player/queue';
import { usePlayerStore } from '../../features/player/store';
import { allEpisodes, filesByEpisode, wordsByEpisode } from '../../features/show/episodes';
import { nextAiring, pageFacts, showTitle, startsOn, titleLang } from '../../features/show/facts';
import { catalogQuery, episodeMetadataQuery, showKey, showPath } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { useShowActions } from '../../features/show/useShowActions';
import { timeAgo } from '../../features/time';
import { EpisodesSection, Seasons } from './EpisodesSection';
import { Header } from './Header';
import { PlayButton } from './PlayButton';
import { ShowMenu, TrailerButton } from './ShowMenu';
import { ShowTabs } from './ShowTabs';

export function ShowScreen() {
  const { anilistId, localId } = useParams();
  const show: WantedShow | null = Number(anilistId)
    ? { anilist: Number(anilistId) }
    : Number(localId)
      ? { local: Number(localId) }
      : null;
  const named = usePlayerStore((state) => (show && 'local' in show ? state.named[show.local] : undefined));
  const { state: arrival } = useLocation();
  const renamed = (arrival as { sameShow?: string } | null)?.sameShow;
  // The local address whose page has been on screen.
  const [seen, setSeen] = useState<string>();
  if (show && 'local' in show && named === undefined && seen !== showKey(show)) setSeen(showKey(show));

  if (!show) return <Navigate to="/browse" replace />;
  // It has its AniList ID by now, and no place in the history for the address without one.
  const stays = named !== undefined && seen === showKey(show);
  if (named !== undefined && !stays) return <Navigate to={`/show/${named}`} replace />;
  // The page keeps its key under the new address, and with it its place.
  const key = stays ? showKey(show) : (renamed ?? showKey(show));
  return (
    <>
      {stays && <Navigate to={`/show/${named}`} replace state={{ sameShow: key }} />}
      <Show key={key} show={stays ? { anilist: named } : show} />
    </>
  );
}

function Show({ show }: { show: WantedShow }) {
  const { t } = useTranslation(['show', 'common', 'local']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const id = showKey(show);
  const isLocal = 'local' in show;
  const mode = settings.data?.['playback.mode'] ?? 'sub';
  const language = settings.data?.['ui.title_language'] ?? 'english';
  const catalog = useQuery(catalogQuery(show));
  const unread = useHeldError(catalog, id);
  const listing = useCatalogRefresh({
    id,
    due: catalog.data?.stale === true,
    ask: () => commands.catalog_show(show, true),
    cached: catalogQuery(show).queryKey,
  });
  const files = useQuery(showFilesQuery(show));
  const details = useQuery({ ...episodeMetadataQuery(isLocal ? 0 : show.anilist), enabled: !isLocal });
  const actions = useShowActions(show);

  const known = catalog.data;
  const info = known?.info ?? null;
  const found = useMemo(() => filesByEpisode(files.data ?? []), [files.data]);
  const onDisk = useMemo(() => [...found.keys()], [found]);
  const episodes = useMemo(() => allEpisodes(onDisk, info), [onDisk, info]);
  const words = useMemo(() => wordsByEpisode(info, details.data), [info, details.data]);

  const list = useRef<HTMLElement>(null);
  const { state: arrival, key: visit } = useLocation();
  const { toEpisodes, checkMatch } = (arrival as { toEpisodes?: boolean; checkMatch?: boolean } | null) ?? {};
  const navigation = useNavigationType();
  // A "Check match" mark of a card leads here with the question already asked. Back does not.
  const [matching, setMatching] = useState(() => navigation === 'PUSH' && checkMatch === true);
  // Each opening starts with nothing chosen.
  const [openings, setOpenings] = useState(0);
  const opener = useRef<HTMLElement | null>(null);
  const more = useRef<HTMLButtonElement>(null);
  const wrongShow = useCallback(
    (from: HTMLElement | null) => {
      opener.current = from;
      setOpenings((made) => made + 1);
      setMatching(true);
    },
    [setMatching],
  );
  // What is said of the show may outlive this page, and asks whichever page of it is on screen.
  useEffect(() => {
    useShowStore.setState({ page: { show: id, askMatch: () => wrongShow(more.current) } });
    return () => useShowStore.setState({ page: null });
  }, [id, wrongShow]);
  // Each opening is a form of its own, with nothing left of an earlier one.
  const [scoring, setScoring] = useState({ open: false, openings: 0 });
  const watchlist = useRef<HTMLButtonElement>(null);
  const loaded = !files.isPending;
  // "Episodes" of the player's menu leads here, and each press is a visit of its own.
  useEffect(() => {
    if (toEpisodes && loaded) list.current?.scrollIntoView?.({ block: 'start' });
  }, [toEpisodes, loaded, visit]);
  const page = useRef<HTMLDivElement>(null);
  const holdingUnread = useFocusAfter(() => page.current?.querySelector<HTMLElement>('h1'));

  // The folder has been matched since: this is the show it is.
  if (isLocal && known?.anilist_id) return <Navigate to={showPath({ anilist: known.anilist_id })} replace />;

  const title = (info && showTitle(info, language)) || known?.title || t('untitled');
  const unrefreshed = known?.stale ? listing.failed : null;
  const unlisted = info ? null : unrefreshed;
  const withoutRetry = unlisted?.code === 'catalog.not_found' || unlisted?.code === 'catalog.rate_limited';
  const unnamed = known && !info && !known.title && known.stale && !listing.isFetchedAfterMount;
  const start = (episode: EpisodeNumber, intent: Intent, how?: How) => {
    // Without an AniList ID the player cannot look the file up.
    const file_id = how?.file_id ?? (isLocal ? found.get(episode)?.[0]?.id : undefined);
    void play(client, { show, title, episode, mode, ...how, ...(file_id !== undefined && { file_id }) }, intent);
  };

  const itemOf = (episode: EpisodeNumber): QueueItem => ({
    show,
    title,
    episode,
    mode,
    file_id: found.get(episode)?.[0]?.id ?? null,
  });

  const unaired = info?.status === 'NOT_YET_RELEASED' && onDisk.length === 0;
  const manage = (
    <EmptyState
      size="sm"
      message={t('local:show.no_local_files')}
      action={<Button onClick={() => void navigate('/library')}>{t('local:show.manage_folders')}</Button>}
    />
  );
  const instead = files.isPending ? (
    <Waiting on="computer">
      {Array.from({ length: 5 }, (_, at) => (
        <Skeleton key={at} className="h-22 w-full rounded-sm" />
      ))}
    </Waiting>
  ) : unaired ? (
    <p className="text-text-secondary">{startsOn(info)}</p>
  ) : episodes.length === 0 ? (
    manage
  ) : null;

  return (
    <div ref={page} className="flex flex-col gap-8">
      {(catalog.isPending && !unread) || unnamed ? (
        <Waiting on="anilist">
          <Header
            words={() => (
              <>
                <Skeleton className="h-10 w-64 max-w-full" />
                <Skeleton className="h-4 w-80 max-w-full" />
              </>
            )}
            actions={() => <Skeleton className="h-12 w-40 rounded-full" />}
          />
        </Waiting>
      ) : (
        <Header
          banner={info?.banner ? bannerOf(info.anilist_id) : undefined}
          poster={info?.poster ? coverOf(info.anilist_id) : undefined}
          color={info?.cover_color ?? undefined}
          words={(onPicture) => (
            <Words
              title={title}
              info={info}
              onDisk={onDisk.length}
              hasFiles={!!files.data?.length}
              updated={info && unrefreshed ? known?.fetched_at : null}
              onPicture={onPicture}
              onCheck={known?.needs_check ? wrongShow : undefined}
            />
          )}
          actions={(onPicture) => (
            <>
              {isLocal && (
                <Button
                  ref={handOnFocus}
                  variant="primary"
                  size="lg"
                  onClick={(event) => wrongShow(event.currentTarget)}
                >
                  {t('match_to_anilist')}
                </Button>
              )}
              <PlayButton
                episodes={onDisk}
                saved={known?.episodes ?? []}
                gold={!isLocal}
                ranges={!isLocal}
                onPicture={onPicture}
                onPlay={start}
                onShuffle={() => void playInOrder(client, shuffled(onDisk).map(itemOf))}
              />
              <WatchlistButton
                ref={watchlist}
                onScore={() => setScoring(({ openings }) => ({ open: true, openings: openings + 1 }))}
                title={title}
                entry={known?.library ?? null}
                onStatus={actions.setStatus}
                onRemove={actions.remove}
              />
              <TrailerButton trailer={info?.trailer} />
              <ShowMenu
                trigger={more}
                onPicture={onPicture}
                onWrongShow={known && !isLocal ? () => wrongShow(more.current) : undefined}
                title={title}
                anilist={known?.anilist_id ?? null}
                onRefresh={() => {
                  if (!isLocal) void listing.refetch();
                  void files.refetch();
                }}
              />
            </>
          )}
        />
      )}

      {unread && (
        <div {...holdingUnread}>
          <LoadError error={unread} busy={catalog.isFetching} onAction={() => void catalog.refetch()} />
        </div>
      )}
      {unlisted && (
        <LoadError
          error={unlisted}
          busy={listing.isFetching}
          buttonRef={handOnFocus}
          onAction={withoutRetry ? undefined : () => void listing.refetch()}
        />
      )}

      <ShowTabs
        info={info}
        files={files.data ?? []}
        language={language}
        onPlayFile={(file) => start(file.episode ?? '1', 'beginning', { file_id: file.id })}
        episodes={
          <EpisodesSection
            ref={list}
            show={id}
            episodes={episodes}
            files={found}
            words={words}
            minutes={info?.duration_min}
            instead={instead}
            notice={!instead && onDisk.length === 0 && manage}
            seasons={info && <Seasons relations={info.relations} language={language} />}
            saved={known?.episodes ?? []}
            // What is left over from an earlier visit may be out of date.
            settled={catalog.isFetchedAfterMount}
            progress={known?.library?.progress}
            onPlay={start}
            onMark={actions.mark}
            itemOf={itemOf}
          />
        }
      />

      {known?.library && scoring.openings > 0 && (
        <ScoreDatesDialog
          // The two dialogs count their openings apart, and are siblings.
          key={`score-${scoring.openings}`}
          open={scoring.open}
          onOpenChange={(open) => setScoring((before) => ({ ...before, open }))}
          title={title}
          entry={known.library}
          onSave={actions.change}
          returnFocus={() => watchlist.current}
        />
      )}

      {known && (
        <WrongShowDialog
          key={`match-${openings}`}
          open={matching}
          onClose={() => setMatching(false)}
          show={show}
          catalog={known}
          onNewAddress={() => void files.refetch()}
          // What opened it may be gone by now, and then the heading has the focus.
          returnFocus={() => (opener.current?.isConnected ? opener.current : document.querySelector('h1'))}
        />
      )}
    </div>
  );
}

/** What the header says of the show. */
function Words({
  title,
  info,
  onDisk,
  hasFiles,
  updated,
  onPicture,
  onCheck,
}: {
  title: string;
  info: ShowInfo | null;
  /** How many episodes of it are on this computer. */
  onDisk: number;
  hasFiles: boolean;
  /** When AniList was last asked, where that is too long ago. */
  updated: number | null | undefined;
  onPicture: boolean;
  /** Asks whether it is the right show, where that is in doubt. */
  onCheck?: (from: HTMLElement) => void;
}) {
  const { t } = useTranslation(['show', 'common', 'local']);
  const native = info?.title_native && info.title_native !== title ? info.title_native : undefined;
  const airing = info && nextAiring(info);
  return (
    <>
      <ScreenHeading display>
        <span lang={titleLang(title)}>{title}</span>
      </ScreenHeading>
      {native && (
        <p lang={titleLang(native)} className={onPicture ? undefined : 'text-text-secondary'}>
          {native}
        </p>
      )}
      {info && <Line items={pageFacts(info, { outOf: 100 })} onPicture={onPicture} />}
      {(hasFiles || onCheck) && (
        <div className="flex flex-wrap items-center gap-2">
          {hasFiles && (
            <Badge icon={<HardDrive />}>
              {onDisk > 0 ? t('local:episodes_on_disk', { count: onDisk }) : t('local:badge.on_disk')}
            </Badge>
          )}
          {onCheck && (
            <button
              type="button"
              ref={handOnFocus}
              onClick={(event) => onCheck(event.currentTarget)}
              className="flex min-h-9 w-fit items-center rounded-full controller:min-h-12"
            >
              <Badge icon={<CircleHelp />}>{t('common:check_match')}</Badge>
            </button>
          )}
        </div>
      )}
      {airing && <p className={cn('text-label', !onPicture && 'text-accent')}>{airing}</p>}
      {info?.synopsis && (
        // AniList writes it in English. All of it is among the details.
        <p lang="en" className="line-clamp-3 max-w-prose text-body-lg">
          {info.synopsis}
        </p>
      )}
      {updated != null && (
        <p className={cn('text-caption', !onPicture && 'text-text-muted')}>
          {t('last_updated', { when: timeAgo(updated) })}
        </p>
      )}
    </>
  );
}

/**
 * For a button that an answer can take away: the focus it has then goes to the heading. It is
 * one function for all renders, so that it lets go only when the button does.
 */
function handOnFocus(button: HTMLButtonElement | null) {
  return () => {
    if (button && document.activeElement === button) document.querySelector<HTMLElement>('h1')?.focus();
  };
}

/** Facts side by side, which take another line where there is no room. */
function Line({ items, onPicture }: { items: readonly string[]; onPicture: boolean }) {
  if (items.length === 0) return null;
  return (
    <ul className={cn('flex flex-wrap gap-x-3 text-caption', !onPicture && 'text-text-secondary')}>
      {items.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}
