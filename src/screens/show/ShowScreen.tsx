// SPDX-License-Identifier: GPL-3.0-or-later
// A show and its episodes (docs/02, Show page).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  ChevronDown,
  CircleHelp,
  Copy,
  Download,
  Ellipsis,
  ExternalLink,
  ListVideo,
  Play,
  RefreshCw,
  RotateCcw,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, useLocation, useNavigate, useNavigationType, useParams } from 'react-router';
import type { CatalogShow } from '../../api/bindings/CatalogShow';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { bannerUrl, coverUrl } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBackends, useEngineStatus, useSettings } from '../../app/queries';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { useFocusAfter } from '../../components/useHeldFocus';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { Segmented } from '../../components/ui/Segmented';
import { Skeleton } from '../../components/ui/Skeleton';
import { showToast } from '../../components/ui/toasts';
import { Waiting } from '../../components/Waiting';
import { ScoreDatesDialog } from '../../components/ScoreDatesDialog';
import { WatchlistButton } from '../../components/WatchlistButton';
import { WrongShowDialog } from '../../components/WrongShowDialog';
import { useCatalogRefresh } from '../../features/catalog/useCatalogRefresh';
import { playerName } from '../../features/player/names';
import { play, type How, type Intent } from '../../features/player/play';
import { PlayWith } from '../../features/player/PlayWith';
import { usePlayerStore } from '../../features/player/store';
import { nextAiring, pageFacts, showTitle, startsOn, titleLang } from '../../features/show/facts';
import { nextUp } from '../../features/show/nextUp';
import { catalogQuery, episodesKey, showKey } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { useDownloadDialog, type Ask } from '../../features/downloads/dialogStore';
import { useEpisodeMarks } from '../../features/downloads/marks';
import { useShowActions } from '../../features/show/useShowActions';
import { timeAgo } from '../../features/time';
import { EpisodesSection } from './EpisodesSection';
import { Header } from './Header';
import { RangeDialog } from './RangeDialog';
import { Related } from './Related';
import { Synopsis } from './Synopsis';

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
  const { t } = useTranslation(['show', 'common', 'search', 'nav']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const status = useEngineStatus();
  const scope = status.data?.mode_scope;
  const id = showKey(show);
  const mode = useShowStore((state) => state.modes[id]) ?? settings.data?.['playback.mode'] ?? 'sub';
  const dubMissing = useShowStore((state) => state.dubMissing[id]);
  const catalog = useQuery(catalogQuery(show));
  const unread = useHeldError(catalog, id);
  const listing = useCatalogRefresh({
    id,
    due: catalog.data?.stale === true,
    ask: () => commands.catalog_show(show, true),
    cached: catalogQuery(show).queryKey,
  });
  const key = episodesKey(show, mode, scope);
  const episodes = useQuery({
    queryKey: key,
    queryFn: () => commands.engine_episodes(show, mode, { byUser: true }),
    // Both say which list this is: asked before them, the source would be asked twice.
    enabled: !settings.isPending && !status.isPending,
  });
  // The version is the call's own: the page may show the other by the time it ends.
  const refresh = useMutation({
    mutationFn: (asked: Mode) => commands.engine_episodes(show, asked, { refresh: true, byUser: true }),
    onSuccess: (list, asked) => {
      client.setQueryData(episodesKey(show, asked, scope), list);
      useShowStore.getState().setDubMissing(id, false);
    },
  });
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
  const actions = useShowActions(show);
  // Each opening is a form of its own, with nothing left of an earlier one.
  const [scoring, setScoring] = useState({ open: false, openings: 0 });
  const watchlist = useRef<HTMLButtonElement>(null);
  const loaded = episodes.data !== undefined;
  // Listing them may have needed a search for the show's address, which nothing tells of. The
  // show is read again for it once, as one may have none.
  const unaddressed = loaded && catalog.data?.source_ref === null;
  const reread = useRef(false);
  useEffect(() => {
    if (!unaddressed || reread.current) return;
    reread.current = true;
    void client.invalidateQueries({ queryKey: ['catalog_show', id] });
  }, [unaddressed, client, id]);
  // "Episodes" of the player's menu leads here, and each press is a visit of its own.
  useEffect(() => {
    if (toEpisodes && loaded) list.current?.scrollIntoView?.({ block: 'start' });
  }, [toEpisodes, loaded, visit]);

  const info = catalog.data?.info;
  const language = settings.data?.['ui.title_language'] ?? 'english';
  const title = (info && showTitle(info, language)) || catalog.data?.title || t('untitled');
  const download = (ask: Pick<Ask, 'choice' | 'episode' | 'selected' | 'returnFocus'>) =>
    useDownloadDialog.getState().ask({ show, title, ...ask });
  // What is cached is shown where there is any, and then only its age is told.
  const unrefreshed = catalog.data?.stale ? listing.failed : null;
  const unlisted = info ? null : unrefreshed;
  const updated = info && unrefreshed ? catalog.data?.fetched_at : null;
  // AniList no longer has the show, or is asked again without anyone having to.
  const withoutRetry = unlisted?.code === 'catalog.not_found' || unlisted?.code === 'catalog.rate_limited';
  // A show that neither a search nor AniList has named yet, such as a related one.
  const unnamed = catalog.data && !info && !catalog.data.title && catalog.data.stale && !listing.isFetchedAfterMount;
  // Whether what was asked for anew is the list on the screen.
  const ofThis = scope !== 'all' || refresh.variables === mode;
  const refreshing = refresh.isPending && ofThis;
  const notRefreshed = ofThis ? refresh.error : null;
  const asked = JSON.stringify(key);
  const heldRefresh = useHeldError({ error: notRefreshed, data: refresh.data, isFetching: refresh.isPending }, asked);
  const heldList = useHeldError(episodes, asked);
  const failed = heldRefresh ?? (episodes.data ? null : heldList);
  const holdingRetry = useFocusAfter(() => list.current?.querySelector<HTMLElement>('#episodes'));
  // One run against the source at a time, whichever control asks.
  const refreshList = () => {
    if (!refresh.isPending && !episodes.isFetching) refresh.mutate(mode);
  };
  const start = (episode: EpisodeNumber, intent: Intent, how?: How) =>
    void play(client, { show, title, episode, mode, ...how }, intent);
  // The host answers with an error where there is no list. After a search of its own, a shifted
  // result is a show that the source does not have.
  const code = failed ? toIpcError(failed).code : undefined;
  const { marks, incomplete, here: onDisk } = useEpisodeMarks(catalog.data?.anilist_id ?? undefined, mode);
  // Where the list cannot be loaded, what is on this computer can still be played. That the
  // source has no episode, or not the show, is an answer and is said as such.
  const unloaded = code !== undefined && code !== 'engine.no_episodes' && code !== 'engine.result_shifted';
  const here = unloaded && !episodes.data ? onDisk : [];
  const listed = here.length ? here : episodes.data;
  const retry = () => (notRefreshed ? refresh.mutate(mode) : void episodes.refetch());
  const dubless = code === 'engine.no_episodes' && scope === 'all' && mode === 'dub';
  // AniList says when, and the source has nothing yet: no episode of it, or not the show.
  const unaired =
    info?.status === 'NOT_YET_RELEASED' &&
    (code === 'engine.no_episodes' || code === 'engine.result_shifted' || episodes.data?.length === 0);
  // The catalog is asked without the source, so it is told apart.
  const gone = unread && toIpcError(unread).code === 'engine.result_shifted';
  const page = useRef<HTMLDivElement>(null);
  const holdingUnread = useFocusAfter(() => page.current?.querySelector<HTMLElement>('h1'));
  const searchAgain = () => void navigate(`/search?${new URLSearchParams({ q: catalog.data?.title ?? '' })}`);

  if (gone) {
    return (
      <div className="flex flex-col gap-4">
        <ScreenHeading>{t('nav:show')}</ScreenHeading>
        <LoadError error={unread} action={t('search_again')} onAction={() => void navigate(-1)} />
      </div>
    );
  }

  const instead = here.length ? null : unaired ? (
    <p className="text-text-secondary">{startsOn(info)}</p>
  ) : code === 'engine.result_shifted' ? (
    <EmptyState
      size="sm"
      message={t('not_available')}
      action={<Button onClick={searchAgain}>{t('search_by_hand')}</Button>}
    />
  ) : dubless ? (
    <p className="text-text-secondary">{t('no_dub')}</p>
  ) : code === 'engine.no_episodes' ? (
    // Nothing has failed: there is nothing yet.
    <p className="text-text-secondary">{errorText(toIpcError(failed)).body}</p>
  ) : failed ? (
    <div {...holdingRetry}>
      <LoadError
        error={failed}
        busy={refresh.isPending || episodes.isFetching}
        // What failed is what is done again, a refresh past the cache too.
        onAction={retry}
      />
    </div>
  ) : !episodes.data ? (
    <Waiting>
      {Array.from({ length: 5 }, (_, at) => (
        <Skeleton key={at} className="h-11 w-full rounded-sm" />
      ))}
    </Waiting>
  ) : null;

  const native = info?.title_native && info.title_native !== title ? info.title_native : undefined;
  const airing = info && nextAiring(info);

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
          art={title}
          banner={info?.banner ? bannerUrl(info.anilist_id) : undefined}
          poster={info?.poster ? coverUrl(info.anilist_id, 'extra_large') : undefined}
          color={info?.cover_color ?? undefined}
          // Over a picture all of them are white.
          words={(onPicture) => (
            <>
              <ScreenHeading display>
                <span lang={titleLang(title)}>{title}</span>
              </ScreenHeading>
              {native && (
                <p lang={titleLang(native)} className={onPicture ? undefined : 'text-text-secondary'}>
                  {native}
                </p>
              )}
              {info && <Line items={pageFacts(info)} onPicture={onPicture} />}
              {/* AniList writes them in English. */}
              {info && <Line label={t('genres')} lang="en" items={info.genres} onPicture={onPicture} />}
              {airing && <p>{airing}</p>}
              {updated != null && (
                <p className={cn('text-caption', !onPicture && 'text-text-muted')}>
                  {t('last_updated', { when: timeAgo(updated) })}
                </p>
              )}
              {catalog.data?.needs_check && (
                <button
                  type="button"
                  ref={handOnFocus}
                  onClick={(event) => wrongShow(event.currentTarget)}
                  className="flex min-h-9 w-fit items-center rounded-full controller:min-h-12"
                >
                  <Badge icon={<CircleHelp />}>{t('common:check_match')}</Badge>
                </button>
              )}
              {'local' in show && (
                <Button ref={handOnFocus} onClick={(event) => wrongShow(event.currentTarget)}>
                  {t('match_to_anilist')}
                </Button>
              )}
            </>
          )}
          actions={(onPicture) => (
            <>
              <Primary episodes={listed} saved={catalog.data?.episodes ?? []} onPicture={onPicture} onPlay={start} />
              <WatchlistButton
                ref={watchlist}
                onScore={() => setScoring(({ openings }) => ({ open: true, openings: openings + 1 }))}
                title={title}
                entry={catalog.data?.library ?? null}
                busy={actions.identifying}
                onStatus={actions.setStatus}
                onRemove={actions.remove}
              />
              <Button
                icon={<Download />}
                disabled={!episodes.data?.length}
                onClick={(event) => {
                  const opener = event.currentTarget;
                  download({ choice: 'unwatched', returnFocus: () => opener });
                }}
              >
                {t('download')}
              </Button>
              <ShowMenu
                trigger={more}
                onPicture={onPicture}
                onWrongShow={catalog.data ? () => wrongShow(more.current) : undefined}
                title={title}
                anilist={catalog.data?.anilist_id ?? null}
                onRefresh={() => {
                  if ('anilist' in show) void listing.refetch();
                  refreshList();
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

      {info?.synopsis && <Synopsis text={info.synopsis} />}

      <EpisodesSection
        ref={list}
        show={id}
        version={
          <Segmented
            label={t('version')}
            hideLabel
            options={[
              { value: 'sub', label: t('sub') },
              { value: 'dub', label: t(dubMissing && scope !== 'all' ? 'dub_not_found' : 'dub') },
            ]}
            value={mode}
            onChange={(next) => useShowStore.getState().setMode(id, next)}
          />
        }
        status={
          <p role="status" className="ms-auto text-text-muted">
            {refreshing
              ? t('common:asking_source')
              : // As many as the show has go without saying.
                episodes.data &&
                !instead &&
                episodes.data.length !== info?.episodes_total &&
                t('available', { count: episodes.data.length })}
          </p>
        }
        episodes={listed}
        instead={instead}
        notice={
          here.length > 0 && (
            <div {...holdingRetry} className="flex flex-wrap items-center gap-2">
              <p className="text-text-secondary">{t('only_downloaded')}</p>
              <Button loading={refresh.isPending || episodes.isFetching} onClick={retry}>
                {t('common:retry')}
              </Button>
            </div>
          )
        }
        marks={marks}
        incomplete={incomplete}
        saved={catalog.data?.episodes ?? []}
        // What is left over from an earlier visit may be out of date.
        settled={catalog.isFetchedAfterMount}
        progress={catalog.data?.library?.progress}
        onPlay={start}
        onMark={actions.mark}
        onDownload={download}
      />

      {info && info.relations.length > 0 && <Related relations={info.relations} language={language} />}

      {catalog.data?.library && scoring.openings > 0 && (
        <ScoreDatesDialog
          // The two dialogs count their openings apart, and are siblings.
          key={`score-${scoring.openings}`}
          open={scoring.open}
          onOpenChange={(open) => setScoring((before) => ({ ...before, open }))}
          title={title}
          entry={catalog.data.library}
          onSave={actions.change}
          returnFocus={() => watchlist.current}
        />
      )}

      {catalog.data && (
        <WrongShowDialog
          key={`match-${openings}`}
          open={matching}
          onClose={() => setMatching(false)}
          show={show}
          catalog={catalog.data}
          onNewAddress={refresh.reset}
          // What opened it may be gone by now, and then the heading has the focus.
          returnFocus={() => (opener.current?.isConnected ? opener.current : document.querySelector('h1'))}
        />
      )}
    </div>
  );
}

/** The wait AniList asked for, in milliseconds. False for any other outcome. */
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
function Line({
  items,
  onPicture,
  label,
  lang,
}: {
  items: readonly string[];
  onPicture: boolean;
  label?: string;
  lang?: string;
}) {
  if (items.length === 0) return null;
  return (
    <ul aria-label={label} className={cn('flex flex-wrap gap-x-3 text-caption', !onPicture && 'text-text-secondary')}>
      {items.map((item) => (
        <li key={item} lang={lang}>
          {item}
        </li>
      ))}
    </ul>
  );
}

const LABELS = { play: 'play', continue: 'continue', again: 'watch_again' } as const;
// "Continue" says that it resumes; "Watch again" that it starts over.
const INTENTS = { play: 'resume', continue: 'resume', again: 'beginning' } as const;

/** The one gold button of the page, and the other way to play beside it. */
function Primary({
  episodes,
  saved,
  onPicture,
  onPlay,
}: {
  episodes: EpisodeNumber[] | undefined;
  onPicture: boolean;
  saved: CatalogShow['episodes'];
  onPlay: (episode: EpisodeNumber, intent: Intent, how?: How) => void;
}) {
  const { t } = useTranslation('show');
  const next = nextUp(episodes ?? [], saved);
  const arrow = useRef<HTMLButtonElement>(null);
  // Counted, so that each opening starts from what is next then.
  const [range, setRange] = useState({ open: false, openings: 0 });
  return (
    <div className="flex max-w-full items-center gap-1">
      <Button
        className="min-w-0 shrink"
        variant="primary"
        size="lg"
        icon={<Play />}
        disabled={!next}
        onClick={() => next && onPlay(next.episode, INTENTS[next.kind])}
      >
        {next ? t(LABELS[next.kind], { number: next.episode }) : t('play_nothing')}
      </Button>
      <Menu
        trigger={
          <IconButton
            ref={arrow}
            label={t('play_menu')}
            icon={<ChevronDown />}
            variant={onPicture ? 'on-video' : 'ghost'}
            disabled={!next}
          />
        }
      >
        <MenuItem icon={<RotateCcw />} onClick={() => next && onPlay(next.episode, 'beginning')}>
          {t('from_beginning')}
        </MenuItem>
        <RangeItem onClick={() => setRange(({ openings }) => ({ open: true, openings: openings + 1 }))} />
        <PlayWith onPick={(backend) => next && onPlay(next.episode, INTENTS[next.kind], { backend })} />
      </Menu>
      {range.openings > 0 && episodes && next && (
        <RangeDialog
          key={range.openings}
          open={range.open}
          onClose={() => setRange((before) => ({ ...before, open: false }))}
          episodes={episodes}
          first={next.episode}
          onPlay={(queue) => onPlay(queue[0]!, 'beginning', { queue })}
          returnFocus={() => arrow.current}
        />
      )}
    </div>
  );
}

/**
 * Range play needs a player that says when a file has ended. It goes by the one a play would
 * use now, also where that is what is left after others.
 */
function RangeItem({ onClick }: { onClick: () => void }) {
  const { t } = useTranslation('player');
  const custom = useSettings().data?.['players.custom_name'];
  const backends = useBackends().data;
  const used = backends?.find((one) => one.used);
  const other = backends?.find((one) => one.available && one.control);
  const note =
    !backends || used?.control
      ? undefined
      : used && other
        ? t('range_play.switch', {
            player: playerName(used.backend, custom),
            other: playerName(other.backend, custom),
          })
        : t('range_play.needs_mpv');
  return (
    <MenuItem icon={<ListVideo />} disabled={!used?.control} note={note} onClick={onClick}>
      {t('range_play.menu')}
    </MenuItem>
  );
}

function ShowMenu({
  trigger,
  onPicture,
  title,
  anilist,
  onRefresh,
  onWrongShow,
}: {
  trigger: Ref<HTMLButtonElement>;
  onPicture: boolean;
  title: string;
  anilist: number | null;
  onRefresh: () => void;
  onWrongShow?: () => void;
}) {
  const { t } = useTranslation('show');
  const open = () =>
    commands.app_open_external(`https://anilist.co/anime/${anilist}`).catch((error: unknown) => {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    });
  const copy = () =>
    navigator.clipboard.writeText(title).then(
      () => showToast({ level: 'success', message: t('copied') }),
      () => showToast({ level: 'danger', message: t('copy_failed') }),
    );

  return (
    <Menu
      trigger={
        <IconButton ref={trigger} label={t('more')} icon={<Ellipsis />} variant={onPicture ? 'on-video' : 'ghost'} />
      }
    >
      {anilist !== null && (
        <MenuItem icon={<ExternalLink />} onClick={() => void open()}>
          {t('open_anilist')}
        </MenuItem>
      )}
      <MenuItem icon={<RefreshCw />} onClick={onRefresh}>
        {t('refresh_show')}
      </MenuItem>
      {onWrongShow && (
        <MenuItem icon={<CircleHelp />} onClick={onWrongShow}>
          {t('wrong_show.menu')}
        </MenuItem>
      )}
      <MenuItem icon={<Copy />} onClick={() => void copy()}>
        {t('copy_title')}
      </MenuItem>
    </Menu>
  );
}
