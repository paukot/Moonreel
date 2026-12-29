// SPDX-License-Identifier: GPL-3.0-or-later
// VLC-default keyboard shortcuts for WatchScreen (docs/05-player.md: libmpv's own bindings are off).
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import type { TrackInfo } from '../../api/bindings/TrackInfo';
import { keyIsTaken, layerIsOpen } from '../../app/useShortcuts';
import { sendPlayer } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { clockTime } from '../../features/time';

const ASPECT_RATIOS = ['auto', '16:9', '4:3', '21:9', '1:1'] as const;
const ZOOM_STEPS = [0, 0.1, 0.25, 0.5] as const;

function trackName(track: TrackInfo, fallback: string): string {
  const parts = [track.title, track.lang?.toUpperCase()].filter(Boolean);
  return parts.length > 0 ? parts.join(' · ') : fallback;
}

function nextTrackInCycle(tracks: TrackInfo[]): TrackInfo | null {
  if (tracks.length === 0) return null;
  const activeIdx = tracks.findIndex((tr) => tr.selected);
  if (activeIdx === -1) return tracks[0] ?? null;
  if (activeIdx === tracks.length - 1) return null;
  return tracks[activeIdx + 1] ?? null;
}

function clampSpeed(value: number): number {
  return Number(Math.max(0.25, Math.min(4, value)).toFixed(2));
}

export function useWatchShortcuts({
  active,
  fullWindow,
  seekSmall,
  seekLarge,
  revealControls,
  onToggleFullscreen,
  onExitFullscreen,
  onBack,
  onToggleStats,
  onToggleShortcuts,
  onOsd,
}: {
  active: boolean;
  fullWindow: boolean;
  seekSmall: number;
  seekLarge: number;
  revealControls: () => void;
  onToggleFullscreen: () => void;
  onExitFullscreen: () => void;
  onBack: () => void;
  onToggleStats: () => void;
  onToggleShortcuts?: () => void;
  onOsd?: (message: string) => void;
}) {
  const { t } = useTranslation('player');

  useEffect(() => {
    if (!active) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (keyIsTaken(event)) return;
      if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
      if (event.target instanceof HTMLElement && event.target.isContentEditable) return;
      if (layerIsOpen()) return;

      const snapshot = usePlayerStore.getState().snapshot;

      const ctrl = event.ctrlKey || event.metaKey;
      const { altKey: alt, shiftKey: shift } = event;
      const lower = event.key.toLowerCase();

      // Escape: exit fullscreen first, otherwise navigate back (preventing duplicate handling in useShortcuts).
      if (event.key === 'Escape' && !ctrl && !alt && !shift) {
        event.preventDefault();
        if (fullWindow) {
          onExitFullscreen();
        } else {
          onBack();
        }
        return;
      }

      // VLC Media Info / Codec Stats: Ctrl+I or Ctrl+J
      if (ctrl && !alt && !shift && (lower === 'i' || lower === 'j')) {
        event.preventDefault();
        revealControls();
        onToggleStats();
        return;
      }

      // VLC Arrow Seeking:
      //   Ctrl+Alt+Left/Right -> ±5 min (300 s)
      //   Ctrl+Left/Right     -> ±1 min (60 s)
      //   Alt+Left/Right      -> short jump (±seekLarge)
      //   Shift+Left/Right    -> very short jump (±3 s)
      //   Left/Right          -> short jump (±seekSmall)
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
        const dir = event.key === 'ArrowRight' ? 1 : -1;
        let delta: number;
        if (ctrl && alt) delta = 300;
        else if (ctrl) delta = 60;
        else if (alt) delta = seekLarge;
        else if (shift) delta = 3;
        else delta = seekSmall;

        event.preventDefault();
        revealControls();
        void sendPlayer({ seek_by: dir * delta });
        onOsd?.(`${dir > 0 ? '+' : '−'}${delta}s`);
        return;
      }

      // VLC Volume: Ctrl+Up/Down (exact VLC default) and bare Up/Down.
      if ((event.key === 'ArrowUp' || event.key === 'ArrowDown') && !alt && !shift) {
        const dir = event.key === 'ArrowUp' ? 1 : -1;
        event.preventDefault();
        revealControls();
        const nextVol = Math.max(0, Math.min(100, (snapshot?.volume ?? 80) + dir * 5));
        void sendPlayer({ set_volume: nextVol });
        onOsd?.(`${nextVol}%`);
        return;
      }

      // Do not intercept other Ctrl/Alt combos (e.g. Ctrl+Q, Ctrl+1..5, Ctrl+,).
      if (ctrl || alt) return;

      switch (event.key) {
        case ' ':
          event.preventDefault();
          revealControls();
          void sendPlayer('toggle_pause');
          break;
        case 'f':
        case 'F':
        case 'F11':
          event.preventDefault();
          revealControls();
          onToggleFullscreen();
          break;
        case 's':
          event.preventDefault();
          void sendPlayer('stop');
          break;
        case 'S':
          // Shift+S: VLC Snapshot / Screenshot
          event.preventDefault();
          revealControls();
          void sendPlayer('screenshot');
          onOsd?.(t('osd.screenshot'));
          break;
        case 'm':
        case 'M': {
          event.preventDefault();
          revealControls();
          const nextMuted = !snapshot?.muted;
          void sendPlayer({ set_muted: nextMuted });
          onOsd?.(nextMuted ? t('osd.muted') : t('osd.unmuted'));
          break;
        }
        case 'v': {
          // VLC Cycle Subtitle Track
          event.preventDefault();
          revealControls();
          const subTracks = (snapshot?.tracks ?? []).filter((tr) => tr.kind === 'sub');
          if (subTracks.length === 0) {
            const nextVis = !snapshot?.subtitles_visible;
            void sendPlayer({ set_subtitles_visible: nextVis });
            onOsd?.(nextVis ? t('osd.subtitles_on') : t('osd.subtitles_off'));
          } else {
            const nextSub = nextTrackInCycle(subTracks);
            void sendPlayer({ set_subtitle_track: nextSub ? nextSub.id : null });
            if (nextSub && !snapshot?.subtitles_visible) {
              void sendPlayer({ set_subtitles_visible: true });
            }
            onOsd?.(nextSub ? trackName(nextSub, t('menu.track_unnamed', { id: nextSub.id })) : t('osd.subtitles_off'));
          }
          break;
        }
        case 'V': {
          // Shift+V: Toggle subtitle visibility
          event.preventDefault();
          revealControls();
          const nextVis = !snapshot?.subtitles_visible;
          void sendPlayer({ set_subtitles_visible: nextVis });
          onOsd?.(nextVis ? t('osd.subtitles_on') : t('osd.subtitles_off'));
          break;
        }
        case 'b':
        case 'B': {
          // VLC Cycle Audio Track
          event.preventDefault();
          revealControls();
          const audioTracks = (snapshot?.tracks ?? []).filter((tr) => tr.kind === 'audio');
          if (audioTracks.length > 0) {
            const nextAudio = nextTrackInCycle(audioTracks);
            void sendPlayer({ set_audio_track: nextAudio ? nextAudio.id : null });
            onOsd?.(
              nextAudio ? trackName(nextAudio, t('menu.track_unnamed', { id: nextAudio.id })) : t('osd.audio_off'),
            );
          }
          break;
        }
        case 'g':
        case 'G': {
          // VLC Subtitle delay −50 ms
          event.preventDefault();
          revealControls();
          const nextDelay = Number(((snapshot?.subtitle_delay ?? 0) - 0.05).toFixed(3));
          void sendPlayer({ set_subtitle_delay: nextDelay });
          const ms = Math.round(nextDelay * 1000);
          onOsd?.(`${ms >= 0 ? '+' : ''}${ms} ms`);
          break;
        }
        case 'h':
        case 'H': {
          // VLC Subtitle delay +50 ms
          event.preventDefault();
          revealControls();
          const nextDelay = Number(((snapshot?.subtitle_delay ?? 0) + 0.05).toFixed(3));
          void sendPlayer({ set_subtitle_delay: nextDelay });
          const ms = Math.round(nextDelay * 1000);
          onOsd?.(`${ms >= 0 ? '+' : ''}${ms} ms`);
          break;
        }
        case 'j':
        case 'J': {
          // VLC Audio delay −50 ms
          event.preventDefault();
          revealControls();
          const nextDelay = Number(((snapshot?.audio_delay ?? 0) - 0.05).toFixed(3));
          void sendPlayer({ set_audio_delay: nextDelay });
          const ms = Math.round(nextDelay * 1000);
          onOsd?.(`${ms >= 0 ? '+' : ''}${ms} ms`);
          break;
        }
        case 'k':
        case 'K': {
          // VLC Audio delay +50 ms
          event.preventDefault();
          revealControls();
          const nextDelay = Number(((snapshot?.audio_delay ?? 0) + 0.05).toFixed(3));
          void sendPlayer({ set_audio_delay: nextDelay });
          const ms = Math.round(nextDelay * 1000);
          onOsd?.(`${ms >= 0 ? '+' : ''}${ms} ms`);
          break;
        }
        case ']': {
          event.preventDefault();
          revealControls();
          const next = clampSpeed((snapshot?.speed ?? 1) + 0.1);
          void sendPlayer({ set_speed: next });
          onOsd?.(t('more.times', { speed: next }));
          break;
        }
        case '[': {
          event.preventDefault();
          revealControls();
          const next = clampSpeed((snapshot?.speed ?? 1) - 0.1);
          void sendPlayer({ set_speed: next });
          onOsd?.(t('more.times', { speed: next }));
          break;
        }
        case '+': {
          event.preventDefault();
          revealControls();
          const next = clampSpeed((snapshot?.speed ?? 1) + 0.25);
          void sendPlayer({ set_speed: next });
          onOsd?.(t('more.times', { speed: next }));
          break;
        }
        case '-': {
          event.preventDefault();
          revealControls();
          const next = clampSpeed((snapshot?.speed ?? 1) - 0.25);
          void sendPlayer({ set_speed: next });
          onOsd?.(t('more.times', { speed: next }));
          break;
        }
        case '=': {
          event.preventDefault();
          revealControls();
          void sendPlayer({ set_speed: 1 });
          onOsd?.(t('more.times', { speed: 1 }));
          break;
        }
        case 'n':
          if (snapshot?.has_next) {
            event.preventDefault();
            revealControls();
            void sendPlayer('next');
          }
          break;
        case 'p':
          if (snapshot?.has_previous) {
            event.preventDefault();
            revealControls();
            void sendPlayer('previous');
          }
          break;
        case 'N':
        case 'PageUp': {
          // VLC Shift+N (or PageUp): Next chapter
          const pos = snapshot?.position ?? 0;
          const nextCh = snapshot?.chapters.find((ch) => ch.time > pos + 1);
          if (nextCh) {
            event.preventDefault();
            revealControls();
            void sendPlayer({ seek_to: nextCh.time });
            onOsd?.(nextCh.title);
          }
          break;
        }
        case 'P':
        case 'PageDown': {
          // VLC Shift+P (or PageDown): Previous chapter
          const pos = snapshot?.position ?? 0;
          const prevCh = snapshot ? [...snapshot.chapters].reverse().find((ch) => ch.time < pos - 2) : undefined;
          if (prevCh) {
            event.preventDefault();
            revealControls();
            void sendPlayer({ seek_to: prevCh.time });
            onOsd?.(prevCh.title);
          }
          break;
        }
        case 'e':
          // VLC Next frame
          event.preventDefault();
          revealControls();
          void sendPlayer('frame_step');
          break;
        case 'E':
          // Shift+E: Previous frame
          event.preventDefault();
          revealControls();
          void sendPlayer('frame_back_step');
          break;
        case 'l':
        case 'L': {
          // VLC Toggle loop
          event.preventDefault();
          revealControls();
          const nextLoop = !snapshot?.loop_file;
          void sendPlayer({ set_loop_file: nextLoop });
          onOsd?.(nextLoop ? t('osd.loop_on') : t('osd.loop_off'));
          break;
        }
        case 'a':
        case 'A': {
          // VLC Cycle aspect ratio
          event.preventDefault();
          revealControls();
          const current = snapshot?.aspect_ratio ?? 'auto';
          const idx = ASPECT_RATIOS.indexOf(current as (typeof ASPECT_RATIOS)[number]);
          const nextRatio = ASPECT_RATIOS[(idx + 1) % ASPECT_RATIOS.length] ?? 'auto';
          void sendPlayer({ set_aspect_ratio: nextRatio });
          onOsd?.(nextRatio);
          break;
        }
        case 'z': {
          // VLC Cycle zoom
          event.preventDefault();
          revealControls();
          const currentZoom = snapshot?.video_zoom ?? 0;
          const nextZoom = ZOOM_STEPS.find((z) => z > currentZoom + 0.01) ?? ZOOM_STEPS[0];
          void sendPlayer({ set_video_zoom: nextZoom });
          onOsd?.(`${Math.round((1 + nextZoom) * 100)}%`);
          break;
        }
        case 'Z':
          // Shift+Z: Reset zoom
          event.preventDefault();
          revealControls();
          void sendPlayer({ set_video_zoom: 0 });
          onOsd?.('100%');
          break;
        case 'd':
        case 'D': {
          // VLC Toggle deinterlace
          event.preventDefault();
          revealControls();
          const nextDeint = !snapshot?.deinterlace;
          void sendPlayer({ set_deinterlace: nextDeint });
          onOsd?.(nextDeint ? t('osd.deinterlace_on') : t('osd.deinterlace_off'));
          break;
        }
        case 't':
        case 'T': {
          // VLC Show current time / duration
          event.preventDefault();
          revealControls();
          if (snapshot) {
            const pos = clockTime(snapshot.position);
            const dur = snapshot.duration ? clockTime(snapshot.duration) : '';
            onOsd?.(dur ? `${pos} / ${dur}` : pos);
          }
          break;
        }
        case '?':
        case 'F1':
          event.preventDefault();
          onToggleShortcuts?.();
          break;
        default:
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown, { capture: true });
    return () => window.removeEventListener('keydown', onKeyDown, { capture: true });
  }, [
    active,
    fullWindow,
    onBack,
    onExitFullscreen,
    onOsd,
    onToggleFullscreen,
    onToggleShortcuts,
    onToggleStats,
    revealControls,
    seekLarge,
    seekSmall,
    t,
  ]);
}
