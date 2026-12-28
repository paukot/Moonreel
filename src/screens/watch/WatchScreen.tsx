// SPDX-License-Identifier: GPL-3.0-or-later
// Miruro-style Watch Theater screen for the in-window libmpv player (docs/05-player.md).
// Left column: rounded 16:9 transparent video stage (synced to GtkGLArea via `set_video_rect`),
// quick action strip (Auto Skip, Auto Next, Lights off, Prev/Next), and Show Info card.
// Right column: rich Episodes card (thumbnail list / number grid / reverse sort) and Related shows.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  ArrowLeft,
  ArrowUpDown,
  Captions,
  Check,
  FastForward,
  Info,
  LayoutGrid,
  LightbulbOff,
  List,
  Maximize,
  Minimize2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useNavigate } from 'react-router';
import { commands } from '../../api/commands';
import { bannerUrl, coverUrl, episodeThumbUrl } from '../../api/images';
import { toggleFullscreen } from '../../api/window';
import { settingsQuery, useSettings } from '../../app/queries';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { cn } from '../../components/ui/cn';
import { localShowFilesQuery } from '../../features/local/queries';
import { sendPlayer } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { cardFacts } from '../../features/show/facts';
import { catalogQuery } from '../../features/show/show';
import { clockTime } from '../../features/time';
import { PlayerContextMenu } from './PlayerContextMenu';
import { StatsOverlay } from './StatsOverlay';

const HIDE_AFTER_MS = 3000;
const SINGLE_CLICK_DELAY_MS = 220;
const SPEEDS = [0.75, 1, 1.25, 1.5, 2] as const;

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

function EpisodeThumb({ fileId, fallback }: { fileId: number; fallback: string | null }) {
  const [failed, setFailed] = useState(false);
  const src = failed ? fallback : (safeImg(() => episodeThumbUrl(fileId)) ?? fallback);
  if (!src) return null;
  return (
    <img
      src={src}
      alt=""
      aria-hidden="true"
      loading="lazy"
      onError={() => {
        if (!failed) setFailed(true);
      }}
      className="size-full object-cover"
    />
  );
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
  const [reversed, setReversed] = useState(false);
  const [gridView, setGridView] = useState(false);

  const hideTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clickTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const scrollerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    return () => {
      if (clickTimer.current) clearTimeout(clickTimer.current);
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

  const episodes = useMemo(() => {
    const seen = new Set<string>();
    const list: {
      fileId: number;
      episode: string;
      fileName: string;
      resolution: string | null;
      codec: string | null;
      audio: string | null;
      watched: boolean;
    }[] = [];
    for (const file of localFiles.data ?? []) {
      if (file.kind === 'extra') continue;
      const ep = file.episode ?? (file.kind === 'movie' ? '1' : null);
      if (!ep || seen.has(ep)) continue;
      seen.add(ep);
      list.push({
        fileId: file.id,
        episode: ep,
        fileName: file.path.split('/').pop() ?? file.path,
        resolution: file.resolution,
        codec: file.video_codec,
        audio: file.audio_tags,
        watched: watchedSet.has(ep),
      });
    }
    return reversed ? [...list].reverse() : list;
  }, [localFiles.data, reversed, watchedSet]);

  const currentFile = useMemo(
    () => episodes.find((e) => e.episode === snapshot?.episode) ?? null,
    [episodes, snapshot?.episode],
  );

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

  // Sync the native GtkGLArea rectangle to the 16:9 video stage container on layout/resize/scroll.
  useEffect(() => {
    if (!embedded) return;
    const syncRect = () => {
      if (fullWindow) {
        void sendPlayer({ set_video_rect: null });
        return;
      }
      const el = stageRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        void sendPlayer({
          set_video_rect: {
            x: Math.round(r.left),
            y: Math.round(r.top),
            width: Math.round(r.width),
            height: Math.round(r.height),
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
      observer?.disconnect();
      window.removeEventListener('resize', syncRect);
      scroller?.removeEventListener('scroll', syncRect);
    };
  }, [embedded, fullWindow]);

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

  // Keyboard shortcuts (docs/05-player.md: libmpv's own bindings are off).
  useEffect(() => {
    if (!active) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
      revealControls();
      switch (event.key) {
        case ' ':
        case 'k':
        case 'K':
          event.preventDefault();
          void sendPlayer('toggle_pause');
          break;
        case 'ArrowLeft':
          event.preventDefault();
          void sendPlayer({ seek_by: -seekSmall });
          break;
        case 'ArrowRight':
          event.preventDefault();
          void sendPlayer({ seek_by: seekSmall });
          break;
        case 'j':
        case 'J':
          event.preventDefault();
          void sendPlayer({ seek_by: -seekLarge });
          break;
        case 'l':
        case 'L':
          event.preventDefault();
          void sendPlayer({ seek_by: seekLarge });
          break;
        case 'ArrowUp':
          event.preventDefault();
          void sendPlayer({ set_volume: Math.min(100, (snapshot?.volume ?? 80) + 5) });
          break;
        case 'ArrowDown':
          event.preventDefault();
          void sendPlayer({ set_volume: Math.max(0, (snapshot?.volume ?? 80) - 5) });
          break;
        case 'm':
        case 'M':
          void sendPlayer({ set_muted: !snapshot?.muted });
          break;
        case 's':
        case 'S':
          void sendPlayer({ set_subtitles_visible: !snapshot?.subtitles_visible });
          break;
        case 'f':
        case 'F':
          setFullWindow((fw) => !fw);
          void toggleFullscreen();
          break;
        case 'n':
        case 'N':
          if (snapshot?.has_next) void sendPlayer('next');
          break;
        case 'I':
          setShowStats((s) => !s);
          break;
        case '.':
          void sendPlayer('frame_step');
          break;
        case ',':
          void sendPlayer('frame_back_step');
          break;
        case 'Escape':
          if (fullWindow) {
            setFullWindow(false);
            void toggleFullscreen();
          } else {
            void navigate(-1);
          }
          break;
        default:
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [active, fullWindow, navigate, revealControls, seekLarge, seekSmall, snapshot]);

  if (!active) {
    return (
      <main className="flex h-dvh flex-col gap-6 bg-canvas p-6">
        <div className="flex items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={() => void navigate(-1)} />
          <ScreenHeading>{t('nav:player')}</ScreenHeading>
        </div>
        <EmptyState
          message={t('empty')}
          action={<Button onClick={() => void navigate('/')}>{t('overlay.back')}</Button>}
        />
      </main>
    );
  }

  const duration = snapshot.duration ?? 0;
  const position = Math.min(snapshot.position, duration || snapshot.position);
  const paused = snapshot.paused || snapshot.state === 'paused';
  const showChrome = controlsVisible || paused || snapshot.state !== 'playing';
  const skipKey = snapshot.skip_offer ? SKIP_LABEL[snapshot.skip_offer.kind] : null;
  const info = catalog.data?.info;
  const poster = anilistId !== null ? safeImg(() => coverUrl(anilistId, 'large')) : null;
  const thumb = anilistId !== null ? safeImg(() => bannerUrl(anilistId)) : null;
  const relations = (info?.relations ?? []).slice(0, 6);
  const facts = info ? cardFacts(info).join(' · ') : '';

  const stageOverlay = (
    <>
      {fullWindow && (
        <header
          className={`duration-base flex items-center justify-between gap-4 bg-gradient-to-b from-scrim to-transparent px-6 py-4 text-on-video transition-opacity ${
            showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
          }`}
        >
          <div className="flex min-w-0 items-center gap-3">
            <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={() => setFullWindow(false)} />
            <div className="min-w-0">
              <ScreenHeading>{snapshot.title}</ScreenHeading>
              <p className="text-caption text-text-secondary">{t('overlay.episode', { episode: snapshot.episode })}</p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {snapshot.capabilities.mini_player && (
              <IconButton
                label={t('overlay.mini_player')}
                icon={<Minimize2 />}
                onClick={() => {
                  void sendPlayer({ set_mini_player: true });
                  void navigate(-1);
                }}
              />
            )}
            <IconButton
              label={t('overlay.fullscreen')}
              icon={<Maximize />}
              onClick={() => {
                setFullWindow(false);
                void toggleFullscreen();
              }}
            />
          </div>
        </header>
      )}

      {/* Center click target + right-click context menu + stats overlay + circular play button */}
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
            onToggleFullscreen={() => {
              setFullWindow((fw) => !fw);
              void toggleFullscreen();
            }}
            onMiniPlayer={() => {
              void sendPlayer({ set_mini_player: true });
              void navigate(-1);
            }}
            onToggleLightsOff={() => setLightsOff((off) => !off)}
            onToggleStats={() => setShowStats((s) => !s)}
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
            setFullWindow((fw) => !fw);
            void toggleFullscreen();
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

      {/* Bottom overlay controls */}
      <footer
        className={`duration-base flex flex-col gap-2.5 bg-gradient-to-t from-scrim to-transparent px-5 pt-4 pb-4 text-on-video transition-opacity ${
          showChrome ? 'opacity-100' : 'pointer-events-none invisible opacity-0'
        }`}
      >
        <div className="relative flex items-center">
          {duration > 0 &&
            snapshot.segments.map((seg, idx) => {
              const left = Math.max(0, Math.min(100, (seg.start / duration) * 100));
              const width = Math.max(0.5, Math.min(100 - left, ((seg.end - seg.start) / duration) * 100));
              return (
                <span
                  key={`${seg.kind}-${idx}`}
                  aria-hidden="true"
                  className="pointer-events-none absolute top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-accent"
                  style={{ left: `${left}%`, width: `${width}%` }}
                />
              );
            })}
          <input
            type="range"
            aria-label={t('bar.seek')}
            min={0}
            max={duration || 1}
            step={0.5}
            value={position}
            disabled={!snapshot.capabilities.seek || duration <= 0}
            onChange={(e) => void sendPlayer({ seek_to: Number(e.target.value) })}
            className="relative z-10 h-2 w-full cursor-pointer accent-accent"
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-1.5">
            <IconButton
              label={t('bar.previous')}
              icon={<SkipBack />}
              disabled={!snapshot.has_previous}
              onClick={() => void sendPlayer('previous')}
            />
            <IconButton
              label={paused ? t('bar.play') : t('bar.pause')}
              icon={paused ? <Play /> : <Pause />}
              onClick={() => void sendPlayer('toggle_pause')}
            />
            <IconButton
              label={t('bar.next')}
              icon={<SkipForward />}
              disabled={!snapshot.has_next}
              onClick={() => void sendPlayer('next')}
            />
            <span className="ms-2 text-caption text-on-video tabular-nums">
              {clockTime(position)} {duration > 0 ? t('bar.duration', { duration: clockTime(duration) }) : ''}
            </span>
          </div>

          <div className="flex items-center gap-2">
            <IconButton
              label={snapshot.muted ? t('more.unmute') : t('more.mute')}
              icon={snapshot.muted ? <VolumeX /> : <Volume2 />}
              onClick={() => void sendPlayer({ set_muted: !snapshot.muted })}
            />
            <input
              type="range"
              aria-label={t('more.volume')}
              min={0}
              max={100}
              value={snapshot.muted ? 0 : snapshot.volume}
              onChange={(e) => void sendPlayer({ set_volume: Number(e.target.value) })}
              className="h-1.5 w-20 cursor-pointer accent-accent"
            />
            <IconButton
              label={t('more.subtitles')}
              icon={<Captions />}
              disabled={!snapshot.capabilities.subtitles}
              onClick={() => void sendPlayer({ set_subtitles_visible: !snapshot.subtitles_visible })}
            />
            <Menu trigger={<Button variant="ghost">{t('more.times', { speed: snapshot.speed })}</Button>}>
              {SPEEDS.map((speed) => (
                <MenuItem key={speed} onClick={() => void sendPlayer({ set_speed: speed })}>
                  {t('more.times', { speed })}
                </MenuItem>
              ))}
            </Menu>
            {snapshot.capabilities.mini_player && (
              <IconButton
                label={t('overlay.mini_player')}
                icon={<Minimize2 />}
                onClick={() => {
                  void sendPlayer({ set_mini_player: true });
                  void navigate(-1);
                }}
              />
            )}
            <IconButton
              label={t('overlay.fullscreen')}
              icon={<Maximize />}
              onClick={() => {
                setFullWindow((fw) => !fw);
                void toggleFullscreen();
              }}
            />
          </div>
        </div>
      </footer>
    </>
  );

  // Fullscreen / Full-window mode: pure edge-to-edge video + floating overlay controls.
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

  // Miruro-style two-column Theater layout.
  const dim = lightsOff ? 'opacity-20 hover:opacity-100 transition-opacity duration-base' : 'transition-opacity';

  return (
    <div ref={scrollerRef} className="h-dvh overflow-y-auto bg-transparent select-none">
      {/* Compact top navigation bar */}
      <header className={cn('flex items-center justify-between gap-4 bg-canvas px-5 py-3', dim)}>
        <div className="flex min-w-0 items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={() => void navigate(-1)} />
          <div className="min-w-0">
            <ScreenHeading>{snapshot.title}</ScreenHeading>
          </div>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-[2400px] flex-col gap-4 bg-transparent p-4 lg:flex-row lg:items-start 2xl:gap-6 2xl:p-6">
        {/* Left Column: 16:9 Video Card + Action Strip + Show Info Card */}
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <section className="rounded-2xl overflow-hidden border border-border/70 bg-transparent">
            {/* 16:9 Transparent Video Stage synced to GtkGLArea */}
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

            {/* Miruro-style Quick Action Strip right below the video */}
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

          {/* Show Info Card below the video */}
          <section
            className={cn(
              'rounded-2xl flex flex-wrap items-center gap-4 border border-border/70 bg-surface-2 p-4',
              dim,
            )}
          >
            {poster && (
              <img
                src={poster}
                alt={snapshot.title}
                className="h-24 w-16 shrink-0 rounded-lg bg-surface-3 object-cover 2xl:h-30 2xl:w-20"
              />
            )}
            <div className="flex min-w-48 flex-1 flex-col gap-1">
              <h2 className="text-title text-text">{t('overlay.episode', { episode: snapshot.episode })}</h2>
              <p className="text-body font-medium text-text-secondary">{snapshot.title}</p>
              {facts && <p className="text-caption text-text-muted">{facts}</p>}
              <div className="mt-1.5 flex flex-wrap items-center gap-2">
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

        {/* Right Column: Rich Episodes Card + Related Shows Card */}
        <aside className={cn('flex w-full shrink-0 flex-col gap-4 min-[2000px]:w-120 lg:w-96 2xl:w-108', dim)}>
          {episodes.length > 0 && (
            <section
              aria-label={t('more.episodes')}
              className="rounded-2xl flex flex-col overflow-hidden border border-border/70 bg-surface-2"
            >
              <div className="flex items-center justify-between gap-2 border-b border-border/60 px-4 py-3">
                <div className="flex items-center gap-2">
                  <h2 className="text-heading">{t('more.episodes')}</h2>
                  <span className="text-caption text-text-muted tabular-nums">{episodes.length}</span>
                </div>
                <div className="flex items-center gap-1">
                  <IconButton
                    label={t('overlay.reverse_order')}
                    icon={<ArrowUpDown />}
                    onClick={() => setReversed((r) => !r)}
                  />
                  <IconButton
                    label={gridView ? t('overlay.view_list') : t('overlay.view_grid')}
                    icon={gridView ? <List /> : <LayoutGrid />}
                    onClick={() => setGridView((g) => !g)}
                  />
                </div>
              </div>

              {gridView ? (
                <ul className="grid max-h-[520px] grid-cols-5 gap-1.5 overflow-y-auto p-3 min-[2000px]:max-h-[940px] 2xl:max-h-[740px]">
                  {episodes.map((ep) => {
                    const current = ep.episode === snapshot.episode;
                    return (
                      <li key={ep.episode}>
                        <button
                          type="button"
                          aria-current={current ? 'true' : undefined}
                          onClick={() => void sendPlayer({ play_episode: ep.episode })}
                          className={cn(
                            'flex h-10 w-full items-center justify-center rounded-lg text-label tabular-nums transition-colors',
                            current
                              ? 'bg-accent font-semibold text-on-accent'
                              : ep.watched
                                ? 'bg-surface-3/60 text-text-muted hover:bg-surface-3 hover:text-text'
                                : 'bg-surface-3 text-text hover:bg-accent-subtle hover:text-accent',
                          )}
                        >
                          {ep.episode}
                        </button>
                      </li>
                    );
                  })}
                </ul>
              ) : (
                <ul className="flex max-h-[540px] flex-col gap-2 overflow-y-auto p-2.5 min-[2000px]:max-h-[960px] 2xl:max-h-[760px]">
                  {episodes.map((ep) => {
                    const current = ep.episode === snapshot.episode;
                    const bgThumb = thumb ?? poster;
                    return (
                      <li key={ep.episode}>
                        <button
                          type="button"
                          aria-current={current ? 'true' : undefined}
                          onClick={() => void sendPlayer({ play_episode: ep.episode })}
                          className={cn(
                            'flex w-full items-center gap-3 rounded-xl p-2 text-start transition-colors',
                            current ? 'bg-accent-subtle ring-1 ring-accent' : 'bg-surface-1/60 hover:bg-surface-3',
                          )}
                        >
                          <div className="relative h-16 w-28 shrink-0 overflow-hidden rounded-lg bg-surface-3 min-[2000px]:h-24 min-[2000px]:w-42 2xl:h-20 2xl:w-36">
                            <EpisodeThumb fileId={ep.fileId} fallback={bgThumb} />
                            <span className="rounded absolute start-1.5 bottom-1.5 bg-canvas/85 px-1.5 py-0.5 text-[11px] font-semibold text-text tabular-nums">
                              {t('overlay.ep_badge', { episode: ep.episode })}
                            </span>
                          </div>
                          <div className="flex min-w-0 flex-1 flex-col gap-1">
                            <div className="flex items-center justify-between gap-2">
                              <span
                                className={cn('truncate text-body font-medium', current ? 'text-accent' : 'text-text')}
                              >
                                {t('overlay.episode', { episode: ep.episode })}
                              </span>
                              {ep.watched && <Check className="size-4 shrink-0 text-accent" aria-hidden="true" />}
                            </div>
                            <span className="truncate text-caption text-text-muted">{ep.fileName}</span>
                            {ep.resolution && (
                              <span className="text-caption text-text-secondary">
                                {[ep.resolution, ep.codec].filter(Boolean).join(' · ')}
                              </span>
                            )}
                          </div>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </section>
          )}

          {/* Related / Franchise Seasons Card */}
          {relations.length > 0 && (
            <section className="rounded-2xl flex flex-col gap-2 border border-border/70 bg-surface-2 p-4">
              <h2 className="text-heading">{t('overlay.related')}</h2>
              <ul className="flex flex-col gap-2">
                {relations.map((rel) => {
                  const relCover = safeImg(() => coverUrl(rel.anilist_id, 'large'));
                  return (
                    <li key={rel.anilist_id}>
                      <Link
                        to={`/show/${rel.anilist_id}`}
                        className="flex items-center gap-3 rounded-xl p-1.5 transition-colors hover:bg-surface-3"
                      >
                        {relCover && (
                          <img
                            src={relCover}
                            alt=""
                            aria-hidden="true"
                            className="h-14 w-10 shrink-0 rounded-md bg-surface-3 object-cover"
                          />
                        )}
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-body font-medium text-text">
                            {rel.title_english ?? rel.title_romaji}
                          </p>
                          <p className="text-caption text-text-muted">{rel.relation}</p>
                        </div>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </section>
          )}
        </aside>
      </main>
    </div>
  );
}
