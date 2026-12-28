// SPDX-License-Identifier: GPL-3.0-or-later
// In-window libmpv player screen (docs/05-player.md, Player UI).
// Transparent over the native GtkGLArea video surface; no backdrop-filter over the video region.
import {
  ArrowLeft,
  Captions,
  FastForward,
  Maximize,
  Minimize2,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { toggleFullscreen } from '../../api/window';
import { useSettings } from '../../app/queries';
import { ScreenHeading } from '../../components/ScreenHeading';
import { Button } from '../../components/ui/Button';
import { EmptyState } from '../../components/ui/EmptyState';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { sendPlayer } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { clockTime } from '../../features/time';

const HIDE_AFTER_MS = 3000;
const SPEEDS = [0.75, 1, 1.25, 1.5, 2] as const;

const SKIP_LABEL = {
  op: 'skip.intro',
  mixed_op: 'skip.intro',
  ed: 'skip.outro',
  mixed_ed: 'skip.outro',
  recap: 'skip.recap',
} as const;

export function WatchScreen() {
  const { t } = useTranslation(['player', 'nav', 'common']);
  const navigate = useNavigate();
  const settings = useSettings().data;
  const seekSmall = settings?.['playback.seek_small'] ?? 5;
  const seekLarge = settings?.['playback.seek_large'] ?? 10;
  const pauseOnMinimise = settings?.['playback.pause_on_minimise'] ?? false;
  const snapshot = usePlayerStore((state) => state.snapshot);
  const offer = usePlayerStore((state) => state.offer);
  const [controlsVisible, setControlsVisible] = useState(true);
  const hideTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const active = snapshot !== null && snapshot.state !== 'idle';
  const embedded = active && snapshot.backend === 'embedded';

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
          void toggleFullscreen();
          break;
        case 'n':
        case 'N':
          if (snapshot?.has_next) void sendPlayer('next');
          break;
        case 'Escape':
          void navigate(-1);
          break;
        default:
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [active, navigate, revealControls, seekLarge, seekSmall, snapshot]);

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

  return (
    <main
      onMouseMove={revealControls}
      onClick={revealControls}
      className={`relative flex h-dvh flex-col justify-between select-none ${
        embedded ? 'bg-transparent' : 'bg-video'
      } ${showChrome ? '' : 'cursor-none'}`}
    >
      {/* Top overlay bar */}
      <header
        className={`duration-base flex items-center justify-between gap-4 bg-gradient-to-b from-scrim to-transparent px-6 py-4 text-on-video transition-opacity ${
          showChrome ? 'opacity-100' : 'pointer-events-none opacity-0'
        }`}
      >
        <div className="flex min-w-0 items-center gap-3">
          <IconButton label={t('overlay.back')} icon={<ArrowLeft />} onClick={() => void navigate(-1)} />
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
          <IconButton label={t('overlay.fullscreen')} icon={<Maximize />} onClick={() => void toggleFullscreen()} />
        </div>
      </header>

      {/* Center click target for play/pause */}
      <div
        className="flex-1"
        onDoubleClick={() => void toggleFullscreen()}
        onClick={(e) => {
          e.stopPropagation();
          if (showChrome) void sendPlayer('toggle_pause');
          else revealControls();
        }}
      />

      {/* Skip segment & Next-episode floating prompts */}
      <div className="pointer-events-none flex flex-col items-end gap-3 px-6 pb-3">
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
            className="shadow-lg pointer-events-auto flex items-center gap-3 rounded-lg border border-border bg-surface-2 px-4 py-3 text-text"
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
        className={`duration-base flex flex-col gap-3 bg-gradient-to-t from-scrim to-transparent px-6 pt-4 pb-5 text-on-video transition-opacity ${
          showChrome ? 'opacity-100' : 'pointer-events-none opacity-0'
        }`}
      >
        {/* Seek bar with AniSkip segment markers */}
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

        {/* Transport & secondary controls */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-2">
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

          <div className="flex items-center gap-3">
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
              className="h-1.5 w-24 cursor-pointer accent-accent"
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
          </div>
        </div>
      </footer>
    </main>
  );
}
