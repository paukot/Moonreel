// SPDX-License-Identifier: GPL-3.0-or-later
// A show and its episodes (docs/02, Show page).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Play, RefreshCw } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, useLocation, useNavigate, useParams } from 'react-router';
import type { CatalogShow } from '../../api/bindings/CatalogShow';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { coverUrl } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { useEngineStatus, useSettings } from '../../app/queries';
import { EpisodeRow } from '../../components/EpisodeRow';
import { LoadError } from '../../components/LoadError';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { RadioGroup } from '../../components/ui/RadioGroup';
import { Skeleton } from '../../components/ui/Skeleton';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { play, type Intent } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { nextUp } from '../../features/show/nextUp';
import { catalogQuery, episodesKey, showKey } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { clockTime, timeAgo } from '../../features/time';

/** `controller:h-14` and the bar below a watched-in-part row make it taller; rows are measured. */
const ROW_HEIGHT = 44;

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

  if (!show) return <Navigate to="/search" replace />;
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
  const { t } = useTranslation(['show', 'search', 'nav']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const status = useEngineStatus();
  const scope = status.data?.mode_scope;
  const id = showKey(show);
  const mode = useShowStore((state) => state.modes[id]) ?? settings.data?.['playback.mode'] ?? 'sub';
  const dubMissing = useShowStore((state) => state.dubMissing[id]);
  const catalog = useQuery(catalogQuery(show));
  // AniList is asked beside the cached answer, which is on screen meanwhile. A failure is the
  // answer here and is not thrown: a query that never had data forgets its error as soon as it
  // asks again, and the message would leave the page, with the focus that was on it.
  const listing = useQuery({
    queryKey: ['catalog_refresh', id],
    queryFn: async () => {
      try {
        await commands.catalog_show(show, true);
      } catch (error) {
        return toIpcError(error);
      }
      await client.invalidateQueries({ queryKey: catalogQuery(show).queryKey });
      return null;
    },
    enabled: catalog.data?.stale === true,
    // AniList asked to slow down, and the message says when it is asked again.
    refetchInterval: ({ state }) => waitAsked(state.data),
  });
  const key = episodesKey(show, mode, scope);
  const episodes = useQuery({
    queryKey: key,
    queryFn: () => commands.engine_episodes(show, mode),
    // Both say which list this is: asked before them, the source would be asked twice.
    enabled: !settings.isPending && !status.isPending,
  });
  // The version is the call's own: the page may show the other by the time it ends.
  const refresh = useMutation({
    mutationFn: (asked: Mode) => commands.engine_episodes(show, asked, true),
    onSuccess: (list, asked) => {
      client.setQueryData(episodesKey(show, asked, scope), list);
      useShowStore.getState().setDubMissing(id, false);
    },
  });
  const list = useRef<HTMLElement>(null);
  const { state: arrival, key: visit } = useLocation();
  const toEpisodes = (arrival as { toEpisodes?: boolean } | null)?.toEpisodes;
  const loaded = episodes.data !== undefined;
  // "Episodes" of the player's menu leads here, and each press is a visit of its own.
  useEffect(() => {
    if (toEpisodes && loaded) list.current?.scrollIntoView?.({ block: 'start' });
  }, [toEpisodes, loaded, visit]);

  const title = catalog.data?.title || t('untitled');
  const info = catalog.data?.info;
  // What is cached is shown where there is any, and then only its age is told.
  // The answer of an earlier visit is still held until this one has its own, and says nothing
  // about now.
  const answer = listing.isFetchedAfterMount ? (listing.data ?? null) : null;
  const unrefreshed = catalog.data?.stale ? answer : null;
  const unlisted = info ? null : unrefreshed;
  const updated = info && unrefreshed ? catalog.data?.fetched_at : null;
  // AniList no longer has the show, or is asked again without anyone having to.
  const withoutRetry = unlisted?.code === 'catalog.not_found' || unlisted?.code === 'catalog.rate_limited';
  const notRefreshed = scope !== 'all' || refresh.variables === mode ? refresh.error : null;
  const failed = notRefreshed ?? (episodes.data ? null : episodes.error);
  const start = (episode: EpisodeNumber, intent: Intent) => void play(client, { show, title, episode, mode }, intent);
  // The host answers with an error where there is no list. After a search of its own, a shifted
  // result is a show that the source does not have.
  const code = failed ? toIpcError(failed).code : undefined;
  const dubless = code === 'engine.no_episodes' && scope === 'all' && mode === 'dub';
  // The catalog is asked without the source, so it is told apart.
  const gone = catalog.error && toIpcError(catalog.error).code === 'engine.result_shifted';
  const searchAgain = () => void navigate(`/search?${new URLSearchParams({ q: catalog.data?.title ?? '' })}`);

  if (gone) {
    return (
      <div className="flex flex-col gap-4">
        <ScreenHeading>{t('nav:show')}</ScreenHeading>
        <LoadError error={catalog.error} action={t('search_again')} onAction={() => void navigate(-1)} />
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-6">
      {catalog.isPending ? (
        <Waiting>
          <Header title={<Skeleton className="h-7 w-64" />}>
            <Skeleton className="h-12 w-40" />
          </Header>
        </Waiting>
      ) : (
        <Header
          title={<ScreenHeading>{title}</ScreenHeading>}
          art={title}
          poster={info?.poster ? coverUrl(info.anilist_id, 'extra_large') : undefined}
          color={info?.cover_color ?? undefined}
        >
          {catalog.error && <LoadError error={catalog.error} onAction={() => void catalog.refetch()} />}
          {unlisted && (
            <LoadError
              error={unlisted}
              busy={listing.isFetching}
              buttonRef={handOnFocus}
              onAction={withoutRetry ? undefined : () => void listing.refetch()}
            />
          )}
          {updated != null && <p className="text-text-muted">{t('last_updated', { when: timeAgo(updated) })}</p>}
          <Primary episodes={episodes.data} saved={catalog.data?.episodes ?? []} onPlay={start} />
        </Header>
      )}

      <section ref={list} aria-labelledby="episodes" className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-4">
          <h2 id="episodes" className="text-title">
            {t('episodes')}
          </h2>
          <RadioGroup
            label={t('version')}
            hideLabel
            options={[
              { value: 'sub', label: t('sub') },
              { value: 'dub', label: t(dubMissing && scope !== 'all' ? 'dub_not_found' : 'dub') },
            ]}
            value={mode}
            onChange={(next) => useShowStore.getState().setMode(id, next)}
          />
          <p role="status" className="ms-auto text-text-muted">
            {episodes.data && t('available', { count: episodes.data.length })}
          </p>
          <IconButton
            label={t('refresh')}
            icon={<RefreshCw />}
            loading={refresh.isPending}
            disabled={!loaded && !episodes.isError}
            onClick={() => refresh.mutate(mode)}
          />
        </div>

        {code === 'engine.result_shifted' ? (
          <EmptyState
            size="sm"
            message={t('not_available')}
            action={<Button onClick={searchAgain}>{t('search_by_hand')}</Button>}
          />
        ) : dubless ? (
          <p className="text-text-secondary">{t('no_dub')}</p>
        ) : failed ? (
          <LoadError
            error={failed}
            onAction={
              code === 'engine.no_episodes'
                ? undefined
                : // What failed is what is done again, a refresh past the cache too.
                  () => (notRefreshed ? refresh.mutate(mode) : void episodes.refetch())
            }
          />
        ) : !episodes.data ? (
          <Waiting>
            {Array.from({ length: 5 }, (_, at) => (
              <Skeleton key={at} className="h-11 w-full" />
            ))}
          </Waiting>
        ) : (
          <Episodes episodes={episodes.data} saved={catalog.data?.episodes ?? []} onPlay={start} />
        )}
      </section>
    </div>
  );
}

/** The wait AniList asked for, in milliseconds. False for any other outcome. */
function waitAsked(error: unknown): number | false {
  if (!error) return false;
  const { code, params } = toIpcError(error);
  return code === 'catalog.rate_limited' ? Math.max(Number(params?.seconds), 1) * 1000 : false;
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

/** The poster, the title and what can be done with the show. */
function Header({
  title,
  art,
  poster,
  color,
  children,
}: {
  title: React.ReactNode;
  art?: string;
  poster?: string;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  children: React.ReactNode;
}) {
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const shown = poster === failed ? undefined : poster;
  return (
    <header className="flex gap-6">
      {/* The heading already names the show, so neither the poster nor what stands for it is read. */}
      <div
        aria-hidden="true"
        className="flex aspect-2/3 w-37 shrink-0 items-center justify-center overflow-hidden rounded-md bg-surface-3"
        style={shown ? { backgroundColor: color } : undefined}
      >
        {shown ? (
          <img src={shown} alt="" className="size-full object-cover" onError={() => setFailed(shown)} />
        ) : (
          art && <span className="line-clamp-4 p-3 text-center text-label wrap-anywhere">{art}</span>
        )}
      </div>
      <div className="flex min-w-0 flex-col items-start justify-end gap-4 wrap-anywhere">
        {title}
        {children}
      </div>
    </header>
  );
}

const LABELS = { play: 'play', continue: 'continue', again: 'watch_again' } as const;
// "Continue" says that it resumes; "Watch again" that it starts over.
const INTENTS = { play: 'resume', continue: 'resume', again: 'beginning' } as const;

function Primary({
  episodes,
  saved,
  onPlay,
}: {
  episodes: EpisodeNumber[] | undefined;
  saved: CatalogShow['episodes'];
  onPlay: (episode: EpisodeNumber, intent: Intent) => void;
}) {
  const { t } = useTranslation('show');
  const next = nextUp(episodes ?? [], saved);
  return (
    <Button
      variant="primary"
      size="lg"
      icon={<Play />}
      disabled={!next}
      onClick={() => next && onPlay(next.episode, INTENTS[next.kind])}
    >
      {next ? t(LABELS[next.kind], { number: next.episode }) : t('play_nothing')}
    </Button>
  );
}

const number = (episode: EpisodeNumber) => episode;

function Episodes({
  episodes,
  saved,
  onPlay,
}: {
  episodes: EpisodeNumber[];
  saved: CatalogShow['episodes'];
  onPlay: (episode: EpisodeNumber, intent: Intent) => void;
}) {
  const { t } = useTranslation('show');
  const rows = new Map(saved.map((row) => [row.episode, row]));
  return (
    <VirtualRows label={t('episodes')} items={episodes} keyOf={number} rowHeight={ROW_HEIGHT}>
      {(episode) => {
        const row = rows.get(episode);
        // In progress is where playing it would go on; a watched one is just watched.
        const stopped = row && !row.watched && row.resume_at !== null && row.duration ? row : undefined;
        return (
          <EpisodeRow
            number={episode}
            watched={row?.watched}
            progress={stopped && stopped.position / stopped.duration!}
            facts={
              stopped &&
              t('stopped_at', { position: clockTime(stopped.position), duration: clockTime(stopped.duration!) })
            }
            onClick={() => onPlay(episode, 'saved')}
          />
        );
      }}
    </VirtualRows>
  );
}
