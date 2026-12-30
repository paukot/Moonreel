// SPDX-License-Identifier: GPL-3.0-or-later
// Miruro-style Watch Theater screen for the in-window libmpv player (docs/05-player.md).
// Left column: rounded 16:9 transparent video stage (synced to GtkGLArea via `set_video_rect`),
// quick action strip (Auto Skip, Auto Next, Lights off, Prev/Next), and Show/Episode Info card.
// Right column: rich Episodes card (frame thumbs, titles & synopses) + More like this & Related.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, FastForward, Info, Maximize, Minimize2, Play } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { commands } from '../../api/commands';
import { coverOf, type PictureSource } from '../../api/images';
import { isFullscreen, setFullscreen, toggleFullscreen } from '../../api/window';
import { settingsQuery, useSettings } from '../../app/queries';
import { Picture } from '../../components/Picture';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { cn } from '../../components/ui/cn';
import { sendPlayer } from '../../features/player/play';
import { PlayerBar } from '../../features/player/PlayerBar';
import { usePlayerStore } from '../../features/player/store';
import { Facts } from '../../components/Facts';
import { cardFacts } from '../../features/show/facts';
import { wantedShow } from '../../features/show/show';
import { PlayerContextMenu } from './PlayerContextMenu';
import { PostPlay } from './PostPlay';
import { useInputModeStore } from '../../nav/inputMode';
import { focusFirst } from '../../nav/spatial';
import { QueuePanel } from './QueuePanel';
import { ShortcutsDialog } from './ShortcutsDialog';
import { StatsOverlay } from './StatsOverlay';
import { UpNext } from './UpNext';
import { useSeasons } from './useSeasons';
import { useVideoStageRect } from './useVideoStageRect';
import { useWatchShortcuts } from './useWatchShortcuts';
import { WatchControls } from './WatchControls';
import { WatchEpisodesSidebar } from './WatchEpisodesSidebar';
import { WatchQuickBar } from './WatchQuickBar';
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

function safeImg(fn: () => PictureSource): PictureSource | null {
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
  const failed = snapshot?.state === 'error';
  const embedded = active && !failed && snapshot.backend === 'embedded';
  const anilistId = snapshot?.anilist_id ?? null;

  const { catalog, own, episodes, seasons, season, chooseSeason, itemOf, playEpisode } = useSeasons(snapshot);

  const toggleSetting = useMutation({
    mutationFn: ({ key, value }: { key: 'playback.auto_skip_intro' | 'playback.auto_next'; value: boolean }) =>
      commands.settings_set(key, value),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
    },
  });

  const currentFile = useMemo(() => own.find((e) => e.episode === snapshot?.episode) ?? null, [own, snapshot?.episode]);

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

  const miniSentRef = useRef(false);

  const handleMiniPlayer = useCallback(() => {
    if (fullWindowRef.current) {
      setFullWindow(false);
      void setFullscreen(false);
    }
    miniSentRef.current = true;
    void sendPlayer({ set_mini_player: true });
    const historyState = window.history.state as { idx?: number } | null;
    if (historyState?.idx === 0) {
      void navigate('/');
    } else {
      void navigate(-1);
    }
  }, [navigate]);

  // Expand from mini-player while on /watch, and shrink to 320x180 mini-player on leave if still playing.
  // `document.documentElement.dataset.videoActive` is owned by `useSessionMirror` so leaving /watch
  // for the mini-player never flashes an opaque WebView over the GtkGLArea.
  useEffect(() => {
    if (!embedded) return;
    miniSentRef.current = false;
    void sendPlayer({ set_mini_player: false });
    return () => {
      if (miniSentRef.current) return;
      const current = usePlayerStore.getState().snapshot;
      if (current && current.backend === 'embedded' && current.state !== 'idle' && current.state !== 'error') {
        void sendPlayer({ set_mini_player: true });
      }
    };
  }, [embedded]);

  // Sync the native GtkGLArea rectangle to the 16:9 video stage container.
  useVideoStageRect({ embedded, fullWindow, stageRef, headerRef, scrollerRef });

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

  const [prevPlayState, setPrevPlayState] = useState(snapshot?.state);
  if (prevPlayState !== snapshot?.state) {
    setPrevPlayState(snapshot?.state);
    if (snapshot?.state === 'playing') {
      setControlsVisible(true);
    }
  }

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
  const handleToggleReversed = useCallback(() => setReversed((r) => !r), []);
  const handleToggleGridView = useCallback(() => setGridView((g) => !g), []);
  const showOsd = useCallback((text: string) => {
    setOsd(text);
    if (osdTimer.current) clearTimeout(osdTimer.current);
    osdTimer.current = setTimeout(() => setOsd(null), 1200);
  }, []);

  useWatchShortcuts({
    active: active && !failed,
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

  const steered = active && !failed && !snapshot.ending;
  useEffect(() => {
    if (!steered) return;
    useInputModeStore.setState({ player: 'steers' });
    return () => useInputModeStore.setState({ player: 'none' });
  }, [steered]);
  // The controls are on screen by now, and one of them has the focus to go on from.
  const browsed = useInputModeStore((state) => state.player === 'browses');
  useEffect(() => {
    if (browsed) focusFirst();
  }, [browsed]);
  // The control that had the focus went with the player.
  useEffect(() => {
    if (failed && document.activeElement === document.body) focusFirst();
  }, [failed]);

  if (snapshot?.ending) return <PostPlay snapshot={snapshot} onBack={handleBack} />;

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
  const showChrome = controlsVisible || browsed || paused || snapshot.state !== 'playing';
  const skipKey = snapshot.skip_offer ? SKIP_LABEL[snapshot.skip_offer.kind] : null;
  const info = catalog?.info;
  const poster = anilistId !== null ? safeImg(() => coverOf(anilistId)) : null;
  const episodeName = t('overlay.episode', { episode: snapshot.episode });

  const steering = (
    <>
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
              className="flex size-16 items-center justify-center rounded-full bg-text/90 text-canvas shadow-raised"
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
        {offer && <UpNext offer={offer} show={wantedShow(anilistId, null)} episodes={own} />}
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
          className={`flex items-center justify-between gap-4 bg-linear-to-b from-video/90 via-video/60 to-transparent px-6 py-4 text-on-video transition-opacity duration-(--duration-base) ${
            showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
          }`}
        >
          <div className="flex min-w-0 items-center gap-3">
            <IconButton
              variant="on-video"
              label={t('overlay.back')}
              icon={<ArrowLeft />}
              onClick={handleExitFullscreen}
            />
            <div className="min-w-0">
              <ScreenHeading>
                <span className="line-clamp-1">{snapshot.title}</span>
              </ScreenHeading>
              <p className="truncate text-caption text-on-video/80">
                <Facts facts={[episodeName, ...(currentFile?.title ? [currentFile.title] : [])]} />
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {!failed && snapshot.capabilities.mini_player && (
              <IconButton
                variant="on-video"
                label={t('overlay.mini_player')}
                icon={<Minimize2 />}
                onClick={handleMiniPlayer}
              />
            )}
            <IconButton
              variant="on-video"
              label={t('overlay.fullscreen')}
              icon={<Maximize />}
              onClick={handleExitFullscreen}
            />
          </div>
        </header>
      )}

      {failed ? (
        <div className="flex flex-1 flex-col justify-end">
          <PlayerBar />
        </div>
      ) : (
        steering
      )}
    </>
  );

  if (fullWindow) {
    return (
      <>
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
        <ShortcutsDialog open={showShortcuts} onOpenChange={setShowShortcuts} />
      </>
    );
  }

  const dim = lightsOff
    ? 'opacity-20 hover:opacity-100 transition-opacity duration-(--duration-base)'
    : 'transition-opacity duration-(--duration-base)';

  return (
    <div ref={scrollerRef} className="@container h-dvh overflow-y-auto bg-transparent select-none">
      <header
        ref={headerRef}
        className={cn('sticky top-0 z-10 flex items-center justify-between gap-4 bg-canvas px-5 py-3', dim)}
      >
        <div className="flex min-w-0 items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={handleBack} />
          <div className="min-w-0">
            <ScreenHeading>
              <span className="line-clamp-1">{snapshot.title}</span>
            </ScreenHeading>
          </div>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-600 flex-col gap-4 bg-transparent p-4 @md:flex-row @md:items-start @lg:gap-6 @lg:p-6">
        <div data-nav-group="episode" className="flex min-w-0 flex-1 flex-col gap-4">
          <section className="overflow-hidden rounded-xl border border-border/70 bg-transparent">
            <div
              ref={stageRef}
              onMouseMove={revealControls}
              onClick={revealControls}
              className={cn(
                'relative isolate flex aspect-video w-full flex-col justify-between overflow-hidden',
                embedded ? 'bg-transparent' : 'bg-video',
                showChrome ? '' : 'cursor-none',
              )}
            >
              {stageOverlay}
            </div>

            <WatchQuickBar
              autoSkip={autoSkip}
              autoNext={autoNext}
              lightsOff={lightsOff}
              hasPrevious={snapshot.has_previous}
              hasNext={snapshot.has_next}
              dimClassName={dim}
              onToggleAutoSkip={() => toggleSetting.mutate({ key: 'playback.auto_skip_intro', value: !autoSkip })}
              onToggleAutoNext={() => toggleSetting.mutate({ key: 'playback.auto_next', value: !autoNext })}
              onToggleLightsOff={() => setLightsOff((off) => !off)}
              onToggleShortcuts={handleToggleShortcuts}
            />
          </section>

          {/* Show & Current Episode Info Card */}
          <section
            className={cn('flex flex-wrap items-start gap-4 rounded-xl border border-border/70 bg-surface-2 p-4', dim)}
          >
            {poster && (
              <span className="block h-24 w-16 shrink-0 overflow-hidden rounded-lg bg-surface-3 @lg:h-30 @lg:w-20">
                <Picture image={poster} width={{ base: 16, '2xl': 20 }} alt={snapshot.title} className="size-full" />
              </span>
            )}
            <div className="flex min-w-48 flex-1 flex-col gap-1">
              <h2 className="text-title text-text">
                <Facts facts={[episodeName, ...(currentFile?.title ? [currentFile.title] : [])]} />
              </h2>
              <p className="text-body font-medium text-text-secondary">{snapshot.title}</p>
              {info && (
                <p className="text-caption text-text-muted">
                  <Facts facts={cardFacts(info)} />
                </p>
              )}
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
                    <Facts
                      facts={[currentFile.resolution, currentFile.codec, currentFile.audio].filter(
                        (fact) => fact !== null,
                      )}
                    />
                  </span>
                )}
              </div>
            </div>
          </section>
        </div>

        <aside
          data-nav-group="lists"
          className={cn('flex w-full shrink-0 flex-col gap-4 @md:w-96 @lg:w-108 @xl:w-120', dim)}
        >
          <QueuePanel queue={snapshot.queue} />
          <WatchEpisodesSidebar
            episodes={episodes}
            seasons={seasons}
            season={season}
            onSeason={chooseSeason}
            onPlay={playEpisode}
            itemOf={itemOf}
            currentEpisode={season === anilistId ? snapshot.episode : null}
            reversed={reversed}
            gridView={gridView}
            onToggleReversed={handleToggleReversed}
            onToggleGridView={handleToggleGridView}
          />
          <WatchRecommendations recommendations={info?.recommendations ?? []} relations={info?.relations ?? []} />
        </aside>
      </main>
      <ShortcutsDialog open={showShortcuts} onOpenChange={setShowShortcuts} />
    </div>
  );
}
