// SPDX-License-Identifier: GPL-3.0-or-later
// A show and its episodes (docs/02, Show page).
import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  ChevronDown,
  CircleHelp,
  Copy,
  Ellipsis,
  ExternalLink,
  FolderOpen,
  HardDrive,
  ListVideo,
  Play,
  RefreshCw,
  RotateCcw,
  Star,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState, type Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { Navigate, useLocation, useNavigate, useNavigationType, useParams } from 'react-router';
import type { CatalogShow } from '../../api/bindings/CatalogShow';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { bannerUrl, coverUrl, episodeThumbUrl } from '../../api/images';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { useBackends, useSettings } from '../../app/queries';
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
import { catalogQuery, episodeMetadataQuery, showKey } from '../../features/show/show';
import { useShowStore } from '../../features/show/store';
import { localShowFilesQuery } from '../../features/local/queries';
import { useShowActions } from '../../features/show/useShowActions';
import { timeAgo } from '../../features/time';
import { EpisodesSection } from './EpisodesSection';
import { Header } from './Header';
import { RangeDialog } from './RangeDialog';
import { Related } from './Related';
import { ShowCharacters, ShowRecommendations, ShowStaff } from './ShowRichSections';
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
  const { t } = useTranslation(['show', 'common', 'search', 'nav', 'local']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const settings = useSettings();
  const id = showKey(show);
  const mode = useShowStore((state) => state.modes[id]) ?? settings.data?.['playback.mode'] ?? 'sub';
  const catalog = useQuery(catalogQuery(show));
  const unread = useHeldError(catalog, id);
  const listing = useCatalogRefresh({
    id,
    due: catalog.data?.stale === true,
    ask: () => commands.catalog_show(show, true),
    cached: catalogQuery(show).queryKey,
  });
  const anilistId = 'anilist' in show ? show.anilist : undefined;
  const localFiles = useQuery({
    ...localShowFilesQuery(anilistId ?? 0),
    enabled: anilistId !== undefined,
  });
  const episodeMeta = useQuery({
    ...episodeMetadataQuery(anilistId ?? 0),
    enabled: anilistId !== undefined,
  });
  const localEpisodeNumbers = (localFiles.data ?? [])
    .filter((f) => f.kind !== 'extra')
    .map((f) => f.episode ?? (f.kind === 'movie' ? '1' : null))
    .filter((ep): ep is string => ep !== null)
    .filter((ep, idx, arr) => arr.indexOf(ep) === idx);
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
  const loaded = !localFiles.isPending;
  // "Episodes" of the player's menu leads here, and each press is a visit of its own.
  useEffect(() => {
    if (toEpisodes && loaded) list.current?.scrollIntoView?.({ block: 'start' });
  }, [toEpisodes, loaded, visit]);

  const info = catalog.data?.info;
  const language = settings.data?.['ui.title_language'] ?? 'english';
  const title = (info && showTitle(info, language)) || catalog.data?.title || t('untitled');
  const unrefreshed = catalog.data?.stale ? listing.failed : null;
  const unlisted = info ? null : unrefreshed;
  const updated = info && unrefreshed ? catalog.data?.fetched_at : null;
  const withoutRetry = unlisted?.code === 'catalog.not_found' || unlisted?.code === 'catalog.rate_limited';
  const unnamed = catalog.data && !info && !catalog.data.title && catalog.data.stale && !listing.isFetchedAfterMount;
  const start = (episode: EpisodeNumber, intent: Intent, how?: How) =>
    void play(client, { show, title, episode, mode, ...how }, intent);
  const listed = localEpisodeNumbers;
  const unaired = info?.status === 'NOT_YET_RELEASED' && localEpisodeNumbers.length === 0;
  const page = useRef<HTMLDivElement>(null);
  const holdingUnread = useFocusAfter(() => page.current?.querySelector<HTMLElement>('h1'));

  const instead = localFiles.isPending ? (
    <Waiting>
      {Array.from({ length: 5 }, (_, at) => (
        <Skeleton key={at} className="h-11 w-full rounded-sm" />
      ))}
    </Waiting>
  ) : unaired ? (
    <p className="text-text-secondary">{startsOn(info)}</p>
  ) : localEpisodeNumbers.length === 0 ? (
    <EmptyState
      size="sm"
      message={t('local:show.no_local_files')}
      action={<Button onClick={() => void navigate('/library')}>{t('local:show.manage_folders')}</Button>}
    />
  ) : null;

  const native = info?.title_native && info.title_native !== title ? info.title_native : undefined;
  const airing = info && nextAiring(info);

  const localExtras = (localFiles.data ?? []).filter((f) => f.kind === 'extra');
  const firstLocal = (localFiles.data ?? [])[0];
  const localTags = firstLocal
    ? [firstLocal.resolution, firstLocal.video_codec, firstLocal.audio_tags, firstLocal.release_group].filter(
        (tag): tag is string => Boolean(tag),
      )
    : [];
  const episodeThumbnails = useMemo(() => {
    const map = new Map<EpisodeNumber, string>();
    for (const file of localFiles.data ?? []) {
      if (file.kind === 'extra') continue;
      const ep = file.episode ?? (file.kind === 'movie' ? '1' : null);
      if (ep && !map.has(ep)) {
        try {
          map.set(ep, episodeThumbUrl(file.id));
        } catch {
          // Image protocol may be unavailable in non-Tauri test environments.
        }
      }
    }
    return map;
  }, [localFiles.data]);
  const filesByEpisode = useMemo(() => {
    const map = new Map<EpisodeNumber, LocalMediaFile[]>();
    for (const file of localFiles.data ?? []) {
      if (file.kind === 'extra') continue;
      const ep = file.episode ?? (file.kind === 'movie' ? '1' : null);
      if (!ep) continue;
      const existing = map.get(ep);
      if (existing) existing.push(file);
      else map.set(ep, [file]);
    }
    return map;
  }, [localFiles.data]);
  const episodeDetails = useMemo(() => {
    const map = new Map<EpisodeNumber, { title?: string | null; synopsis?: string | null }>();
    for (const et of info?.episode_titles ?? []) {
      map.set(et.episode, { title: et.title, synopsis: null });
    }
    for (const meta of episodeMeta.data ?? []) {
      const existing = map.get(meta.episode);
      map.set(meta.episode, {
        title: meta.title ?? existing?.title ?? null,
        synopsis: meta.synopsis ?? null,
      });
    }
    return map;
  }, [episodeMeta.data, info?.episode_titles]);

  return (
    <div ref={page} className="flex flex-col gap-6 2xl:gap-8">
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
          synopsis={info?.synopsis ? <Synopsis text={info.synopsis} /> : undefined}
          words={(onPicture) => (
            <>
              <div className="flex flex-wrap items-center gap-2.5">
                <ScreenHeading display>
                  <span lang={titleLang(title)}>{title}</span>
                </ScreenHeading>
                {firstLocal && (
                  <Badge icon={<HardDrive />} tone="accent">
                    {localEpisodeNumbers.length > 0
                      ? t('local:badge.on_disk_episodes', { count: localEpisodeNumbers.length })
                      : t('local:badge.on_disk')}
                  </Badge>
                )}
              </div>
              {native && (
                <p lang={titleLang(native)} className={onPicture ? undefined : 'text-text-secondary'}>
                  {native}
                </p>
              )}
              {info && <Line items={pageFacts(info)} onPicture={onPicture} />}
              {airing && <p className="text-caption text-accent">{airing}</p>}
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
              <ShowMenu
                trigger={more}
                onPicture={onPicture}
                onWrongShow={catalog.data ? () => wrongShow(more.current) : undefined}
                title={title}
                anilist={catalog.data?.anilist_id ?? null}
                onRefresh={() => {
                  if ('anilist' in show) void listing.refetch();
                  void localFiles.refetch();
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

      {/* AniList-style two-column overview: left metadata sidebar + right main content */}
      <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[14rem_minmax(0,1fr)] xl:grid-cols-[15.5rem_minmax(0,1fr)] 2xl:grid-cols-[17.5rem_minmax(0,1fr)] 2xl:gap-8">
        <MetadataSidebar
          info={info ?? null}
          firstLocal={firstLocal}
          localCount={localEpisodeNumbers.length}
          localTags={localTags}
        />

        <div className="flex min-w-0 flex-col gap-8">
          {info && info.relations.length > 0 && <Related relations={info.relations} language={language} />}

          <EpisodesSection
            ref={list}
            show={id}
            status={
              <p role="status" className="ms-auto text-text-muted">
                {localEpisodeNumbers.length > 0 &&
                  localEpisodeNumbers.length !== info?.episodes_total &&
                  t('available', { count: localEpisodeNumbers.length })}
              </p>
            }
            episodes={listed}
            thumbnails={episodeThumbnails}
            episodeDetails={episodeDetails}
            filesByEpisode={filesByEpisode}
            instead={instead}
            saved={catalog.data?.episodes ?? []}
            // What is left over from an earlier visit may be out of date.
            settled={catalog.isFetchedAfterMount}
            progress={catalog.data?.library?.progress}
            onPlay={start}
            onMark={actions.mark}
          />

          {localExtras.length > 0 && (
            <section aria-labelledby="local-extras" className="flex flex-col gap-2">
              <h2 id="local-extras" className="text-title">
                {t('local:show.extras')}
              </h2>
              <ul className="flex flex-col gap-2">
                {localExtras.map((extra) => {
                  const fileName = extra.path.split('/').pop() ?? extra.path;
                  return (
                    <li
                      key={extra.id}
                      className="flex flex-wrap items-center justify-between gap-3 rounded-lg bg-surface-2 px-4 py-2.5"
                    >
                      <div className="min-w-0">
                        <p className="truncate text-label text-text">{fileName}</p>
                        <p className="text-caption text-text-muted">
                          {[extra.resolution, extra.video_codec, extra.audio_tags].filter(Boolean).join(' · ')}
                        </p>
                      </div>
                      <div className="flex items-center gap-2">
                        <Button
                          variant="primary"
                          icon={<Play />}
                          onClick={() => start(extra.episode ?? '1', 'beginning', { file_id: extra.id })}
                        >
                          {t('row.play')}
                        </Button>
                        <Button
                          variant="ghost"
                          icon={<FolderOpen />}
                          onClick={() => void commands.local_reveal_file(extra.id)}
                        >
                          {t('local:show.reveal_folder')}
                        </Button>
                      </div>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}

          {info && info.characters.length > 0 && <ShowCharacters characters={info.characters} />}
          {info && info.staff.length > 0 && <ShowStaff staff={info.staff} />}
          {info && info.recommendations.length > 0 && (
            <ShowRecommendations recommendations={info.recommendations} language={language} />
          )}
        </div>
      </div>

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
          onNewAddress={() => void localFiles.refetch()}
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

const SIDEBAR_FORMATS = {
  TV: 'format.tv',
  MOVIE: 'format.movie',
  OVA: 'format.ova',
  ONA: 'format.ona',
  SPECIAL: 'format.special',
  TV_SHORT: 'format.tv_short',
} as const;

const SIDEBAR_STATUSES = {
  FINISHED: 'status.finished',
  RELEASING: 'status.releasing',
  NOT_YET_RELEASED: 'status.not_yet_released',
  CANCELLED: 'status.cancelled',
  HIATUS: 'status.hiatus',
} as const;

const SIDEBAR_SEASONS = {
  WINTER: 'meta.seasons.WINTER',
  SPRING: 'meta.seasons.SPRING',
  SUMMER: 'meta.seasons.SUMMER',
  FALL: 'meta.seasons.FALL',
} as const;

const SIDEBAR_SOURCES = {
  ORIGINAL: 'meta.sources.ORIGINAL',
  MANGA: 'meta.sources.MANGA',
  LIGHT_NOVEL: 'meta.sources.LIGHT_NOVEL',
  VISUAL_NOVEL: 'meta.sources.VISUAL_NOVEL',
  VIDEO_GAME: 'meta.sources.VIDEO_GAME',
  NOVEL: 'meta.sources.NOVEL',
  WEB_NOVEL: 'meta.sources.WEB_NOVEL',
  DOUJINSHI: 'meta.sources.DOUJINSHI',
  ANIME: 'meta.sources.ANIME',
  OTHER: 'meta.sources.OTHER',
} as const;

function formatIsoDate(iso: string | null, lang: string): string | null {
  if (!iso) return null;
  const [year, month, day] = iso.split('-').map(Number);
  if (!year) return null;
  const date = new Date(Date.UTC(year, (month || 1) - 1, day || 1));
  return new Intl.DateTimeFormat(lang, {
    year: 'numeric',
    month: month ? 'short' : undefined,
    day: day ? 'numeric' : undefined,
    timeZone: 'UTC',
  }).format(date);
}

/** AniList-style left metadata sidebar with score pill, local files card, and show specs. */
function MetadataSidebar({
  info,
  firstLocal,
  localCount,
  localTags,
}: {
  info: ShowInfo | null;
  firstLocal: LocalMediaFile | undefined;
  localCount: number;
  localTags: string[];
}) {
  const { t, i18n } = useTranslation(['show', 'local']);
  const [showSpoilers, setShowSpoilers] = useState(false);

  const formatKey = info?.format ? SIDEBAR_FORMATS[info.format as keyof typeof SIDEBAR_FORMATS] : undefined;
  const statusKey = info?.status ? SIDEBAR_STATUSES[info.status as keyof typeof SIDEBAR_STATUSES] : undefined;
  const seasonKey = info?.season ? SIDEBAR_SEASONS[info.season as keyof typeof SIDEBAR_SEASONS] : undefined;
  const sourceKey = info?.source ? SIDEBAR_SOURCES[info.source as keyof typeof SIDEBAR_SOURCES] : undefined;
  const seasonLabel =
    seasonKey && info?.season_year
      ? `${t(seasonKey)} ${info.season_year}`
      : seasonKey
        ? t(seasonKey)
        : info?.season_year
          ? String(info.season_year)
          : null;
  const startDate = formatIsoDate(info?.start_date ?? null, i18n.language);
  const endDate = formatIsoDate(info?.end_date ?? null, i18n.language);

  const rows: Array<{ label: string; value: string; lang?: string }> = [];
  if (formatKey) rows.push({ label: t('meta.format'), value: t(formatKey) });
  if (info?.episodes_total != null) rows.push({ label: t('meta.episodes'), value: String(info.episodes_total) });
  if (info?.duration_min != null) {
    rows.push({ label: t('meta.duration'), value: t('minutes', { number: info.duration_min }) });
  }
  if (statusKey) rows.push({ label: t('meta.status'), value: t(statusKey) });
  if (startDate) rows.push({ label: t('meta.start_date'), value: t('meta.date_value', { date: startDate }) });
  if (endDate) rows.push({ label: t('meta.end_date'), value: t('meta.date_value', { date: endDate }) });
  if (seasonLabel) rows.push({ label: t('meta.season'), value: seasonLabel });
  if (info?.score != null) {
    rows.push({ label: t('meta.average_score'), value: t('meta.score_percent', { score: info.score }) });
  }
  if (info?.popularity != null) {
    rows.push({ label: t('meta.popularity'), value: new Intl.NumberFormat(i18n.language).format(info.popularity) });
  }
  if (info?.favourites != null) {
    rows.push({ label: t('meta.favorites'), value: new Intl.NumberFormat(i18n.language).format(info.favourites) });
  }
  if (info && info.studios.length > 0) {
    rows.push({ label: t('meta.studios'), value: info.studios.join(', ') });
  }
  if (info && info.producers.length > 0) {
    rows.push({ label: t('meta.producers'), value: info.producers.join(', ') });
  }
  if (sourceKey) rows.push({ label: t('meta.source'), value: t(sourceKey) });
  if (info?.hashtag) rows.push({ label: t('meta.hashtag'), value: info.hashtag });
  if (info?.title_romaji) rows.push({ label: t('meta.romaji'), value: info.title_romaji });
  if (info?.title_english) rows.push({ label: t('meta.english'), value: info.title_english });
  if (info?.title_native) {
    rows.push({ label: t('meta.native'), value: info.title_native, lang: titleLang(info.title_native) });
  }

  const allTags = info?.tags ?? [];
  const spoilerCount = allTags.filter((tag) => tag.is_spoiler).length;
  const visibleTags = showSpoilers ? allTags : allTags.filter((tag) => !tag.is_spoiler);

  return (
    <aside aria-label={t('meta.title')} className="flex flex-col gap-3">
      {info?.score != null && (
        <div className="flex items-center gap-2.5 rounded-lg bg-surface-2 px-3.5 py-2.5">
          <Star className="size-4 shrink-0 text-accent" aria-hidden="true" />
          <span className="text-label text-text">{t('meta.score_percent', { score: info.score })}</span>
          <span className="text-caption text-text-muted">{t('meta.average_score')}</span>
        </div>
      )}

      {firstLocal && (
        <div className="flex flex-col gap-2.5 rounded-lg border border-border/70 bg-surface-2 p-3.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-caption font-medium text-text-secondary">{t('meta.local_files')}</span>
            <Badge icon={<HardDrive />}>
              {localCount > 0 ? t('local:badge.episodes', { count: localCount }) : t('local:badge.on_disk')}
            </Badge>
          </div>
          {localTags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {localTags.map((tag) => (
                <span key={tag} className="rounded-full bg-surface-3 px-2 py-0.5 text-caption text-text-secondary">
                  {tag}
                </span>
              ))}
            </div>
          )}
          <Button variant="ghost" icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(firstLocal.id)}>
            {t('local:show.reveal_folder')}
          </Button>
        </div>
      )}

      {(rows.length > 0 || (info && info.genres.length > 0)) && (
        <dl className="flex flex-col gap-3 rounded-lg bg-surface-2 p-4">
          {rows.map((row) => (
            <div key={row.label} className="flex flex-col gap-0.5">
              <dt className="text-caption font-medium text-text-secondary">{row.label}</dt>
              <dd lang={row.lang} className="text-caption wrap-anywhere text-text-muted">
                {row.value}
              </dd>
            </div>
          ))}
          {info && info.genres.length > 0 && (
            <div className="flex flex-col gap-1">
              <dt className="text-caption font-medium text-text-secondary">{t('genres')}</dt>
              <dd lang="en" className="flex flex-wrap gap-1.5">
                {info.genres.map((genre) => (
                  <span key={genre} className="rounded-full bg-surface-3 px-2 py-0.5 text-caption text-text-secondary">
                    {genre}
                  </span>
                ))}
              </dd>
            </div>
          )}
        </dl>
      )}

      {allTags.length > 0 && (
        <div className="flex flex-col gap-2 rounded-lg bg-surface-2 p-4">
          <p className="text-caption font-medium text-text-secondary">{t('meta.tags')}</p>
          <ul className="flex flex-col gap-1.5">
            {visibleTags.map((tag) => (
              <li
                key={tag.name}
                lang="en"
                className="flex items-center justify-between gap-2 rounded-md bg-surface-3/60 px-2.5 py-1 text-caption"
              >
                <span className={cn('truncate', tag.is_spoiler ? 'text-accent' : 'text-text-secondary')}>
                  {tag.name}
                </span>
                {tag.rank != null && (
                  <span className="shrink-0 text-text-muted tabular-nums">
                    {t('meta.tag_rank', { rank: tag.rank })}
                  </span>
                )}
              </li>
            ))}
          </ul>
          {spoilerCount > 0 && (
            <Button variant="ghost" onClick={() => setShowSpoilers((s) => !s)}>
              {showSpoilers ? t('meta.hide_spoilers') : t('meta.show_spoilers', { count: spoilerCount })}
            </Button>
          )}
        </div>
      )}
    </aside>
  );
}
