// SPDX-License-Identifier: GPL-3.0-or-later
// VLC-default keyboard shortcuts for WatchScreen (docs/05-player.md: libmpv's own bindings are off).
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import type { TrackInfo } from '../../api/bindings/TrackInfo';
import { isTextField, keyIsTaken, layerIsOpen } from '../../app/useShortcuts';
import { sendPlayer } from '../../features/player/play';
import { usePlayerStore } from '../../features/player/store';
import { clockTime } from '../../features/time';
import { ASPECT_RATIOS, ZOOM_STEPS, zoomOf, zoomPercent } from './picture';
import { useTrackLabel } from './useTrackLabel';

function nextTrackInCycle(tracks: TrackInfo[]): TrackInfo | null {
  if (tracks.length === 0) return null;
  const activeIdx = tracks.findIndex((tr) => tr.selected);
  if (activeIdx === -1) return tracks[0] ?? null;
  if (activeIdx === tracks.length - 1) return null;
  return tracks[activeIdx + 1] ?? null;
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
  onToggleShortcuts: () => void;
  onOsd: (message: string) => void;
}) {
  const { t } = useTranslation(['player']);
  const trackLabel = useTrackLabel();

  useEffect(() => {
    if (!active) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (keyIsTaken(event) || isTextField(event.target) || layerIsOpen()) return;

      const snapshot = usePlayerStore.getState().snapshot;

      const ctrl = event.ctrlKey || event.metaKey;
      const { altKey: alt, shiftKey: shift } = event;
      const lower = event.key.toLowerCase();
      const take = () => {
        event.preventDefault();
        revealControls();
      };
      const delay = (what: 'subtitle_delay' | 'audio_delay', by: number) => {
        take();
        const next = Number(((snapshot?.[what] ?? 0) + by).toFixed(3));
        void sendPlayer(what === 'subtitle_delay' ? { set_subtitle_delay: next } : { set_audio_delay: next });
        const ms = Math.round(next * 1000);
        onOsd(`${ms >= 0 ? '+' : ''}${ms} ms`);
      };
      const speed = snapshot?.speed ?? 1;
      const setSpeed = (wanted: number) => {
        take();
        const next = Number(Math.max(0.25, Math.min(4, wanted)).toFixed(2));
        void sendPlayer({ set_speed: next });
        onOsd(t('more.times', { speed: next }));
      };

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
        take();
        onToggleStats();
        return;
      }

      // A slider that has the focus lives by the plain arrows.
      const slides = event.target instanceof HTMLInputElement && event.target.type === 'range';
      if (slides && event.key.startsWith('Arrow') && !ctrl && !alt && !shift) return;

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

        take();
        void sendPlayer({ seek_by: dir * delta });
        onOsd(`${dir > 0 ? '+' : '−'}${delta}s`);
        return;
      }

      // VLC Volume: Ctrl+Up/Down (exact VLC default) and bare Up/Down.
      if ((event.key === 'ArrowUp' || event.key === 'ArrowDown') && !alt && !shift) {
        const dir = event.key === 'ArrowUp' ? 1 : -1;
        take();
        const nextVol = Math.max(0, Math.min(100, (snapshot?.volume ?? 80) + dir * 5));
        void sendPlayer({ set_volume: nextVol });
        onOsd(`${nextVol}%`);
        return;
      }

      // Do not intercept other Ctrl/Alt combos (e.g. Ctrl+Q, Ctrl+1..5, Ctrl+,).
      if (ctrl || alt) return;

      switch (event.key) {
        case ' ':
          take();
          void sendPlayer('toggle_pause');
          break;
        case 'f':
        case 'F':
        case 'F11':
          take();
          onToggleFullscreen();
          break;
        case 's':
          event.preventDefault();
          void sendPlayer('stop');
          break;
        case 'S':
          // Shift+S: VLC Snapshot / Screenshot
          take();
          void sendPlayer('screenshot');
          onOsd(t('osd.screenshot'));
          break;
        case 'm':
        case 'M': {
          take();
          const nextMuted = !snapshot?.muted;
          void sendPlayer({ set_muted: nextMuted });
          onOsd(nextMuted ? t('osd.muted') : t('osd.unmuted'));
          break;
        }
        case 'v': {
          // VLC Cycle Subtitle Track
          take();
          const subTracks = (snapshot?.tracks ?? []).filter((tr) => tr.kind === 'sub');
          if (subTracks.length === 0) {
            const nextVis = !snapshot?.subtitles_visible;
            void sendPlayer({ set_subtitles_visible: nextVis });
            onOsd(nextVis ? t('osd.subtitles_on') : t('osd.subtitles_off'));
          } else {
            const nextSub = nextTrackInCycle(subTracks);
            void sendPlayer({ set_subtitle_track: nextSub ? nextSub.id : null });
            if (nextSub && !snapshot?.subtitles_visible) {
              void sendPlayer({ set_subtitles_visible: true });
            }
            onOsd(nextSub ? trackLabel(nextSub) : t('osd.subtitles_off'));
          }
          break;
        }
        case 'V': {
          // Shift+V: Toggle subtitle visibility
          take();
          const nextVis = !snapshot?.subtitles_visible;
          void sendPlayer({ set_subtitles_visible: nextVis });
          onOsd(nextVis ? t('osd.subtitles_on') : t('osd.subtitles_off'));
          break;
        }
        case 'b':
        case 'B': {
          // VLC Cycle Audio Track
          take();
          const audioTracks = (snapshot?.tracks ?? []).filter((tr) => tr.kind === 'audio');
          if (audioTracks.length > 0) {
            const nextAudio = nextTrackInCycle(audioTracks);
            void sendPlayer({ set_audio_track: nextAudio ? nextAudio.id : null });
            onOsd(nextAudio ? trackLabel(nextAudio) : t('osd.audio_off'));
          }
          break;
        }
        case 'g':
        case 'G':
          delay('subtitle_delay', -0.05);
          break;
        case 'h':
        case 'H':
          delay('subtitle_delay', 0.05);
          break;
        case 'j':
        case 'J':
          delay('audio_delay', -0.05);
          break;
        case 'k':
        case 'K':
          delay('audio_delay', 0.05);
          break;
        case ']':
          setSpeed(speed + 0.1);
          break;
        case '[':
          setSpeed(speed - 0.1);
          break;
        case '+':
          setSpeed(speed + 0.25);
          break;
        case '-':
          setSpeed(speed - 0.25);
          break;
        case '=':
          setSpeed(1);
          break;
        case 'n':
          if (snapshot?.has_next) {
            take();
            void sendPlayer('next');
          }
          break;
        case 'p':
          if (snapshot?.has_previous) {
            take();
            void sendPlayer('previous');
          }
          break;
        case 'N':
        case 'PageUp': {
          // VLC Shift+N (or PageUp): Next chapter
          const pos = snapshot?.position ?? 0;
          const nextCh = snapshot?.chapters.find((ch) => ch.time > pos + 1);
          if (nextCh) {
            take();
            void sendPlayer({ seek_to: nextCh.time });
            onOsd(nextCh.title);
          }
          break;
        }
        case 'P':
        case 'PageDown': {
          // VLC Shift+P (or PageDown): Previous chapter
          const pos = snapshot?.position ?? 0;
          const prevCh = snapshot ? [...snapshot.chapters].reverse().find((ch) => ch.time < pos - 2) : undefined;
          if (prevCh) {
            take();
            void sendPlayer({ seek_to: prevCh.time });
            onOsd(prevCh.title);
          }
          break;
        }
        case 'e':
          // VLC Next frame
          take();
          void sendPlayer('frame_step');
          break;
        case 'E':
          // Shift+E: Previous frame
          take();
          void sendPlayer('frame_back_step');
          break;
        case 'l':
        case 'L': {
          // VLC Toggle loop
          take();
          const nextLoop = !snapshot?.loop_file;
          void sendPlayer({ set_loop_file: nextLoop });
          onOsd(nextLoop ? t('osd.loop_on') : t('osd.loop_off'));
          break;
        }
        case 'a':
        case 'A': {
          // VLC Cycle aspect ratio
          take();
          const current = ASPECT_RATIOS.findIndex(({ value }) => value === snapshot?.aspect_ratio);
          const next = ASPECT_RATIOS[current + 1] ?? ASPECT_RATIOS[0];
          void sendPlayer({ set_aspect_ratio: next.value });
          onOsd(t(next.key));
          break;
        }
        case 'z': {
          // VLC Cycle zoom
          take();
          const current = zoomPercent(snapshot?.video_zoom ?? 0);
          const next = ZOOM_STEPS.find((percent) => percent > current) ?? ZOOM_STEPS[0];
          void sendPlayer({ set_video_zoom: zoomOf(next) });
          onOsd(`${next}%`);
          break;
        }
        case 'Z':
          // Shift+Z: Reset zoom
          take();
          void sendPlayer({ set_video_zoom: 0 });
          onOsd('100%');
          break;
        case 'd':
        case 'D': {
          // VLC Toggle deinterlace
          take();
          const nextDeint = !snapshot?.deinterlace;
          void sendPlayer({ set_deinterlace: nextDeint });
          onOsd(nextDeint ? t('osd.deinterlace_on') : t('osd.deinterlace_off'));
          break;
        }
        case 't':
        case 'T': {
          // VLC Show current time / duration
          take();
          if (snapshot) {
            const pos = clockTime(snapshot.position);
            const dur = snapshot.duration ? clockTime(snapshot.duration) : '';
            onOsd(dur ? `${pos} / ${dur}` : pos);
          }
          break;
        }
        case '?':
        case 'F1':
          event.preventDefault();
          onToggleShortcuts();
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
    trackLabel,
  ]);
}
