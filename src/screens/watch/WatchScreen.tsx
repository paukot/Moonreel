// SPDX-License-Identifier: GPL-3.0-or-later
// Miruro-style Watch Theater screen for the in-window libmpv player (docs/05-player.md).
// Left column: rounded 16:9 transparent video stage (synced to GtkGLArea via `set_video_rect`),
// quick action strip (Auto Skip, Auto Next, Lights off, Prev/Next), and Show/Episode Info card.
// Right column: rich Episodes card (frame thumbs, titles & synopses) + More like this & Related.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  ArrowLeft,
  FastForward,
  Info,
  Keyboard,
  LightbulbOff,
  Maximize,
  Minimize2,
  Play,
  SkipBack,
  SkipForward,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { commands } from '../../api/commands';
import { bannerUrl, coverUrl } from '../../api/images';
import { isFullscreen, setFullscreen, toggleFullscreen } from '../../api/window';
import { settingsQuery, useSettings } from '../../app/queries';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { cn } from '../../components/ui/cn';
import { localShowFilesQuery } from '../../features/local/queries';
import { sendPlayer } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { cardFacts } from '../../features/show/facts';
import { catalogQuery, episodeMetadataQuery } from '../../features/show/show';
import { PlayerContextMenu } from './PlayerContextMenu';
import { ShortcutsDialog } from './ShortcutsDialog';
import { StatsOverlay } from './StatsOverlay';
import { useWatchShortcuts } from './useWatchShortcuts';
import { WatchControls } from './WatchControls';
import { WatchEpisodesSidebar, type WatchEpisodeEntry } from './WatchEpisodesSidebar';
import { WatchRecommendations } from './WatchRecommendations';

const HIDE_AFTER_MS = 3000;
const SINGLE_CLICK_DELAY_MS = 220;
const STATS_POLL_MS = 2000;

const SKIP_LABEL = {
  op: 'skip.intro',
  mixed_op: 'skip.intro',
  ed: 'skip.outro',
  mixed_ed: 'skip.outro',
  recap: 'skip.recap',
} as const;

function safeImg(fn: () => string): string | null {
  try {
    return fn();
  } catch {
    return null;
  }
}

export function WatchScreen() {
  const { t } = useTranslation(['player', 'nav', 'common', 'show']);
  const navigate = useNavigate();
  const client = useQueryClient();
  const settings = useSettings().data;
  const seekSmall = settings?.['playback.seek_small'] ?? 5;
  const seekLarge = settings?.['playback.seek_large'] ?? 10;
  const pauseOnMinimise = settings?.['playback.pause_on_minimise'] ?? false;
  const autoSkip = Boolean(settings?.['playback.auto_skip_intro']);
  const autoNext = Boolean(settings?.['playback.auto_next']);

  const snapshot = usePlayerStore((state) => state.snapshot);
  const offer = usePlayerStore((state) => state.offer);

  const [controlsVisible, setControlsVisible] = useState(true);
  const [fullWindow, setFullWindow] = useState(false);
  const [lightsOff, setLightsOff] = useState(false);
  const [showStats, setShowStats] = useState(false);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [osd, setOsd] = useState<string | null>(null);
  const [reversed, setReversed] = useState(false);
  const [gridView, setGridView] = useState(false);

  const hideTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const osdTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clickTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const fullWindowRef = useRef(false);
  const stageRef = useRef<HTMLDivElement>(null);
  const headerRef = useRef<HTMLElement>(null);
  const scrollerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    fullWindowRef.current = fullWindow;
  }, [fullWindow]);

  useEffect(() => {
    return () => {
      if (clickTimer.current) clearTimeout(clickTimer.current);
      if (osdTimer.current) clearTimeout(osdTimer.current);
      if (fullWindowRef.current) {
        void setFullscreen(false);
      }
    };
  }, []);

  const active = snapshot !== null && snapshot.state !== 'idle';
  const embedded = active && snapshot.backend === 'embedded';
  const anilistId = snapshot?.anilist_id ?? null;

  const localFiles = useQuery({
    ...localShowFilesQuery(anilistId ?? 0),
    enabled: active && anilistId !== null,
  });

  const catalog = useQuery({
    ...catalogQuery({ anilist: anilistId ?? 0 }),
    enabled: active && anilistId !== null,
  });

  const episodeMeta = useQuery({
    ...episodeMetadataQuery(anilistId ?? 0),
    enabled: active && anilistId !== null,
  });

  const toggleSetting = useMutation({
    mutationFn: ({ key, value }: { key: 'playback.auto_skip_intro' | 'playback.auto_next'; value: boolean }) =>
      commands.settings_set(key, value),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
    },
  });

  const watchedSet = useMemo(() => {
    const set = new Set<string>();
    for (const ep of catalog.data?.episodes ?? []) {
      if (ep.watched) set.add(ep.episode);
    }
    return set;
  }, [catalog.data?.episodes]);

  const episodes = useMemo<WatchEpisodeEntry[]>(() => {
    const kitsuMap = new Map((episodeMeta.data ?? []).map((m) => [m.episode, m]));
    const anilistTitles = new Map((catalog.data?.info?.episode_titles ?? []).map((et) => [et.episode, et.title]));
    const seen = new Set<string>();
    const list: WatchEpisodeEntry[] = [];
    for (const file of localFiles.data ?? []) {
      if (file.kind === 'extra') continue;
      const ep = file.episode ?? (file.kind === 'movie' ? '1' : null);
      if (!ep || seen.has(ep)) continue;
      seen.add(ep);
      const meta = kitsuMap.get(ep);
      list.push({
        fileId: file.id,
        episode: ep,
        fileName: file.path.split('/').pop() ?? file.path,
        title: meta?.title ?? anilistTitles.get(ep) ?? null,
        synopsis: meta?.synopsis ?? null,
        airdate: meta?.airdate ?? null,
        resolution: file.resolution,
        codec: file.video_codec,
        audio: file.audio_tags,
        watched: watchedSet.has(ep),
      });
    }
    return reversed ? [...list].reverse() : list;
  }, [catalog.data?.info?.episode_titles, episodeMeta.data, localFiles.data, reversed, watchedSet]);

  const currentFile = useMemo(
    () => episodes.find((e) => e.episode === snapshot?.episode) ?? null,
    [episodes, snapshot?.episode],
  );

  // Sync fullWindow with OS/WM fullscreen changes (e.g. Hyprland Super+F or F11).
  useEffect(() => {
    if (!active) return;
    let alive = true;
    const syncOsFullscreen = () => {
      void isFullscreen().then((fs) => {
        if (alive) setFullWindow(fs);
      });
    };
    window.addEventListener('resize', syncOsFullscreen);
    return () => {
      alive = false;
      window.removeEventListener('resize', syncOsFullscreen);
    };
  }, [active]);

  const handleToggleFullscreen = useCallback(() => {
    setFullWindow((fw) => !fw);
    void toggleFullscreen();
  }, []);

  const handleExitFullscreen = useCallback(() => {
    setFullWindow(false);
    void setFullscreen(false);
  }, []);

  const handleMiniPlayer = useCallback(() => {
    if (fullWindowRef.current) {
      setFullWindow(false);
      void setFullscreen(false);
    }
    void sendPlayer({ set_mini_player: true });
    void navigate(-1);
  }, [navigate]);

  // Keep the document root transparent over GtkGLArea while on /watch, and shrink to
  // 320x180 mini-player on leave if still playing.
  useEffect(() => {
    if (!embedded) return;
    document.documentElement.dataset.videoActive = 'true';
    void sendPlayer({ set_mini_player: false });
    return () => {
      delete document.documentElement.dataset.videoActive;
      const current = usePlayerStore.getState().snapshot;
      if (current && current.backend === 'embedded' && current.state !== 'idle') {
        void sendPlayer({ set_mini_player: true });
      }
    };
  }, [embedded]);

  // Sync the native GtkGLArea rectangle to the 16:9 video stage container, clipping cleanly below
  // the header when scrolled so the video never bleeds over the top navigation bar.
  useEffect(() => {
    if (!embedded) return;
    let mounted = true;
    const syncRect = () => {
      if (!mounted) return;
      if (fullWindow) {
        void sendPlayer({ set_video_rect: null });
        return;
      }
      const el = stageRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const headerBottom = headerRef.current?.getBoundingClientRect().bottom ?? 0;
      const visibleTop = Math.max(r.top, headerBottom);
      const visibleHeight = r.bottom - visibleTop;
      if (r.width > 0 && visibleHeight > 0) {
        void sendPlayer({
          set_video_rect: {
            x: Math.round(r.left),
            y: Math.round(visibleTop),
            width: Math.round(r.width),
            height: Math.round(visibleHeight),
          },
        });
      }
    };
    syncRect();
    const el = stageRef.current;
    const scroller = scrollerRef.current;
    const observer = typeof ResizeObserver !== 'undefined' && el ? new ResizeObserver(syncRect) : null;
    if (el && observer) observer.observe(el);
    window.addEventListener('resize', syncRect);
    scroller?.addEventListener('scroll', syncRect, { passive: true });
    return () => {
      mounted = false;
      observer?.disconnect();
      window.removeEventListener('resize', syncRect);
      scroller?.removeEventListener('scroll', syncRect);
    };
  }, [embedded, fullWindow]);

  // Poll live media stats every 2 s only while the Shift+I stats HUD is open.
  useEffect(() => {
    if (!embedded || !showStats) return;
    void sendPlayer('refresh_stats');
    const timer = setInterval(() => void sendPlayer('refresh_stats'), STATS_POLL_MS);
    return () => clearInterval(timer);
  }, [embedded, showStats]);

  // Pause in-window playback when the window is minimised/hidden if enabled in Settings.
  useEffect(() => {
    if (!embedded || !pauseOnMinimise) return;
    const onVisibility = () => {
      if (document.hidden && usePlayerStore.getState().snapshot?.state === 'playing') {
        void sendPlayer('pause');
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    return () => document.removeEventListener('visibilitychange', onVisibility);
  }, [embedded, pauseOnMinimise]);

  const revealControls = useCallback(() => {
    if (hideTimer.current) clearTimeout(hideTimer.current);
    setControlsVisible(true);
    if (snapshot?.state === 'playing') {
      hideTimer.current = setTimeout(() => setControlsVisible(false), HIDE_AFTER_MS);
    }
  }, [snapshot?.state]);

  useEffect(() => {
    if (snapshot?.state !== 'playing') return;
    hideTimer.current = setTimeout(() => setControlsVisible(false), HIDE_AFTER_MS);
    return () => {
      if (hideTimer.current) clearTimeout(hideTimer.current);
    };
  }, [snapshot?.state]);

  const handleBack = useCallback(() => void navigate(-1), [navigate]);
  const handleToggleStats = useCallback(() => setShowStats((s) => !s), []);
  const handleToggleShortcuts = useCallback(() => setShowShortcuts((s) => !s), []);
  const showOsd = useCallback((text: string) => {
    setOsd(text);
    if (osdTimer.current) clearTimeout(osdTimer.current);
    osdTimer.current = setTimeout(() => setOsd(null), 1200);
  }, []);

  useWatchShortcuts({
    active,
    snapshot,
    fullWindow,
    seekSmall,
    seekLarge,
    revealControls,
    onToggleFullscreen: handleToggleFullscreen,
    onExitFullscreen: handleExitFullscreen,
    onBack: handleBack,
    onToggleStats: handleToggleStats,
    onToggleShortcuts: handleToggleShortcuts,
    onOsd: showOsd,
  });

  if (!active) {
    return (
      <main className="flex h-dvh flex-col gap-6 bg-canvas p-6">
        <div className="flex items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={handleBack} />
          <ScreenHeading>{t('nav:player')}</ScreenHeading>
        </div>
        <EmptyState
          message={t('empty')}
          action={<Button onClick={() => void navigate('/')}>{t('overlay.back')}</Button>}
        />
      </main>
    );
  }

  const paused = snapshot.paused || snapshot.state === 'paused';
  const showChrome = controlsVisible || paused || snapshot.state !== 'playing';
  const skipKey = snapshot.skip_offer ? SKIP_LABEL[snapshot.skip_offer.kind] : null;
  const info = catalog.data?.info;
  const poster = anilistId !== null ? safeImg(() => coverUrl(anilistId, 'large')) : null;
  const thumb = anilistId !== null ? safeImg(() => bannerUrl(anilistId)) : null;
  const facts = info ? cardFacts(info).join(' · ') : '';

  const stageOverlay = (
    <>
      {osd && (
        <div
          aria-live="polite"
          className="pointer-events-none absolute top-4 right-4 z-30 rounded-lg bg-scrim/90 px-3 py-1.5 text-label font-medium text-on-video shadow-raised"
        >
          {osd}
        </div>
      )}
      {fullWindow && (
        <header
          className={`duration-base flex items-center justify-between gap-4 bg-gradient-to-b from-scrim to-transparent px-6 py-4 text-on-video transition-opacity ${
            showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
          }`}
        >
          <div className="flex min-w-0 items-center gap-3">
            <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={handleExitFullscreen} />
            <div className="min-w-0">
              <ScreenHeading>{snapshot.title}</ScreenHeading>
              <p className="truncate text-caption text-text-secondary">
                {currentFile?.title
                  ? `${t('overlay.episode', { episode: snapshot.episode })} · ${currentFile.title}`
                  : t('overlay.episode', { episode: snapshot.episode })}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {snapshot.capabilities.mini_player && (
              <IconButton label={t('overlay.mini_player')} icon={<Minimize2 />} onClick={handleMiniPlayer} />
            )}
            <IconButton label={t('overlay.fullscreen')} icon={<Maximize />} onClick={handleExitFullscreen} />
          </div>
        </header>
      )}

      {/* Center click target + instant right-click context menu + stats HUD + play button */}
      <ContextMenu
        instant
        className="relative flex flex-1"
        menu={
          <PlayerContextMenu
            snapshot={snapshot}
            paused={paused}
            fullWindow={fullWindow}
            lightsOff={lightsOff}
            showStats={showStats}
            canOpenShow={anilistId !== null}
            canRevealFile={currentFile !== null}
            onToggleFullscreen={handleToggleFullscreen}
            onMiniPlayer={handleMiniPlayer}
            onToggleLightsOff={() => setLightsOff((off) => !off)}
            onToggleStats={handleToggleStats}
            onOpenShow={() => {
              if (anilistId !== null) void navigate(`/show/${anilistId}`);
            }}
            onRevealFile={() => {
              if (currentFile) void commands.local_reveal_file(currentFile.fileId);
            }}
          />
        }
      >
        <div
          data-testid="video-stage-surface"
          className="relative flex flex-1 items-center justify-center"
          onDoubleClick={(e) => {
            e.stopPropagation();
            if (clickTimer.current) {
              clearTimeout(clickTimer.current);
              clickTimer.current = null;
            }
            handleToggleFullscreen();
          }}
          onClick={(e) => {
            if (e.button !== 0) return;
            e.stopPropagation();
            if (e.detail > 1) {
              if (clickTimer.current) {
                clearTimeout(clickTimer.current);
                clickTimer.current = null;
              }
              return;
            }
            revealControls();
            if (clickTimer.current) clearTimeout(clickTimer.current);
            clickTimer.current = setTimeout(() => {
              clickTimer.current = null;
              void sendPlayer('toggle_pause');
            }, SINGLE_CLICK_DELAY_MS);
          }}
        >
          {showStats && <StatsOverlay snapshot={snapshot} fileName={currentFile?.fileName} />}
          {paused && (
            <span
              aria-hidden="true"
              className="shadow-lg flex size-16 items-center justify-center rounded-full bg-text/90 text-canvas transition-transform hover:scale-105"
            >
              <Play className="ms-1 size-7 fill-current" />
            </span>
          )}
        </div>
      </ContextMenu>

      {/* Skip segment & Next-episode floating prompts */}
      <div className="pointer-events-none flex flex-col items-end gap-3 px-5 pb-2">
        {skipKey && (
          <div className="pointer-events-auto">
            <Button variant="primary" icon={<FastForward />} onClick={() => void sendPlayer('skip_segment')}>
              {t(skipKey)}
            </Button>
          </div>
        )}
        {offer && (
          <div
            role="status"
            className="shadow-lg pointer-events-auto flex items-center gap-3 rounded-xl border border-border bg-surface-2 px-4 py-3 text-text"
          >
            <span className="text-label">{t('bar.next_in', { episode: offer.episode, seconds: offer.seconds })}</span>
            <Button variant="primary" onClick={() => void sendPlayer('next')}>
              {t('bar.play_now')}
            </Button>
            <Button variant="ghost" onClick={() => void sendPlayer('cancel_auto_next')}>
              {t('common:cancel')}
            </Button>
          </div>
        )}
      </div>

      <WatchControls
        snapshot={snapshot}
        paused={paused}
        showChrome={showChrome}
        onMiniPlayer={handleMiniPlayer}
        onToggleFullscreen={handleToggleFullscreen}
      />
    </>
  );

  if (fullWindow) {
    return (
      <main
        ref={stageRef}
        onMouseMove={revealControls}
        onClick={revealControls}
        className={cn(
          'relative flex h-dvh flex-col justify-between select-none',
          embedded ? 'bg-transparent' : 'bg-video',
          showChrome ? '' : 'cursor-none',
        )}
      >
        {stageOverlay}
      </main>
    );
  }

  const dim = lightsOff ? 'opacity-20 hover:opacity-100 transition-opacity duration-base' : 'transition-opacity';

  return (
    <div ref={scrollerRef} className="h-dvh overflow-y-auto bg-transparent select-none">
      <header
        ref={headerRef}
        className={cn('sticky top-0 z-10 flex items-center justify-between gap-4 bg-canvas px-5 py-3', dim)}
      >
        <div className="flex min-w-0 items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={handleBack} />
          <div className="min-w-0">
            <ScreenHeading>{snapshot.title}</ScreenHeading>
          </div>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-[2400px] flex-col gap-4 bg-transparent p-4 lg:flex-row lg:items-start 2xl:gap-6 2xl:p-6">
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <section className="rounded-2xl overflow-hidden border border-border/70 bg-transparent">
            <div
              ref={stageRef}
              onMouseMove={revealControls}
              onClick={revealControls}
              className={cn(
                'relative flex aspect-video w-full flex-col justify-between overflow-hidden',
                embedded ? 'bg-transparent' : 'bg-video',
                showChrome ? '' : 'cursor-none',
              )}
            >
              {stageOverlay}
            </div>

            <div
              className={cn(
                'flex flex-wrap items-center justify-between gap-3 border-t border-border/60 bg-surface-2 px-4 py-2.5 text-caption',
                dim,
              )}
            >
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => toggleSetting.mutate({ key: 'playback.auto_skip_intro', value: !autoSkip })}
                  className={cn(
                    'flex items-center gap-1.5 rounded-full px-2.5 py-1 transition-colors',
                    autoSkip
                      ? 'bg-accent-subtle text-accent'
                      : 'text-text-secondary hover:bg-surface-3 hover:text-text',
                  )}
                >
                  <FastForward className="size-3.5" aria-hidden="true" />
                  <span>{t('overlay.auto_skip')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => toggleSetting.mutate({ key: 'playback.auto_next', value: !autoNext })}
                  className={cn(
                    'flex items-center gap-1.5 rounded-full px-2.5 py-1 transition-colors',
                    autoNext
                      ? 'bg-accent-subtle text-accent'
                      : 'text-text-secondary hover:bg-surface-3 hover:text-text',
                  )}
                >
                  <SkipForward className="size-3.5" aria-hidden="true" />
                  <span>{t('overlay.auto_next')}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setLightsOff((off) => !off)}
                  className={cn(
                    'flex items-center gap-1.5 rounded-full px-2.5 py-1 transition-colors',
                    lightsOff
                      ? 'bg-accent-subtle text-accent'
                      : 'text-text-secondary hover:bg-surface-3 hover:text-text',
                  )}
                >
                  <LightbulbOff className="size-3.5" aria-hidden="true" />
                  <span>{t('overlay.lights_off')}</span>
                </button>
                <button
                  type="button"
                  onClick={handleToggleShortcuts}
                  className="flex items-center gap-1.5 rounded-full px-2.5 py-1 text-text-secondary transition-colors hover:bg-surface-3 hover:text-text"
                >
                  <Keyboard className="size-3.5" aria-hidden="true" />
                  <span>{t('overlay.shortcuts')}</span>
                </button>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={!snapshot.has_previous}
                  onClick={() => void sendPlayer('previous')}
                  className="flex items-center gap-1 rounded-full px-2.5 py-1 text-text-secondary transition-colors hover:bg-surface-3 hover:text-text disabled:pointer-events-none disabled:opacity-40"
                >
                  <SkipBack className="size-3.5" aria-hidden="true" />
                  <span>{t('overlay.prev_short')}</span>
                </button>
                <button
                  type="button"
                  disabled={!snapshot.has_next}
                  onClick={() => void sendPlayer('next')}
                  className="flex items-center gap-1 rounded-full px-2.5 py-1 text-text-secondary transition-colors hover:bg-surface-3 hover:text-text disabled:pointer-events-none disabled:opacity-40"
                >
                  <span>{t('overlay.next_short')}</span>
                  <SkipForward className="size-3.5" aria-hidden="true" />
                </button>
              </div>
            </div>
          </section>

          {/* Show & Current Episode Info Card */}
          <section
            className={cn('rounded-2xl flex flex-wrap items-start gap-4 border border-border/70 bg-surface-2 p-4', dim)}
          >
            {poster && (
              <img
                src={poster}
                alt={snapshot.title}
                className="h-24 w-16 shrink-0 rounded-lg bg-surface-3 object-cover 2xl:h-30 2xl:w-20"
              />
            )}
            <div className="flex min-w-48 flex-1 flex-col gap-1">
              <h2 className="text-title text-text">
                {currentFile?.title
                  ? `${t('overlay.episode', { episode: snapshot.episode })} · ${currentFile.title}`
                  : t('overlay.episode', { episode: snapshot.episode })}
              </h2>
              <p className="text-body font-medium text-text-secondary">{snapshot.title}</p>
              {facts && <p className="text-caption text-text-muted">{facts}</p>}
              {currentFile?.synopsis && (
                <p className="mt-1 line-clamp-3 text-body text-text-secondary">{currentFile.synopsis}</p>
              )}
              <div className="mt-2 flex flex-wrap items-center gap-2">
                {anilistId !== null && (
                  <Button variant="secondary" icon={<Info />} onClick={() => void navigate(`/show/${anilistId}`)}>
                    {t('overlay.show_details')}
                  </Button>
                )}
                {currentFile?.resolution && (
                  <span className="rounded-full bg-surface-3 px-2.5 py-1 text-caption text-text-secondary">
                    {[currentFile.resolution, currentFile.codec, currentFile.audio].filter(Boolean).join(' · ')}
                  </span>
                )}
              </div>
            </div>
          </section>
        </div>

        <aside className={cn('flex w-full shrink-0 flex-col gap-4 min-[2000px]:w-120 lg:w-96 2xl:w-108', dim)}>
          <WatchEpisodesSidebar
            episodes={episodes}
            currentEpisode={snapshot.episode}
            fallbackThumb={thumb ?? poster}
            reversed={reversed}
            gridView={gridView}
            onToggleReversed={() => setReversed((r) => !r)}
            onToggleGridView={() => setGridView((g) => !g)}
          />
          <WatchRecommendations recommendations={info?.recommendations ?? []} relations={info?.relations ?? []} />
        </aside>
      </main>
      <ShortcutsDialog open={showShortcuts} onOpenChange={setShowShortcuts} />
    </div>
  );
}
