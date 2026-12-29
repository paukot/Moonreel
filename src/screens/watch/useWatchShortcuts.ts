// SPDX-License-Identifier: GPL-3.0-or-later
// Keyboard shortcuts for WatchScreen (docs/05-player.md: libmpv's own bindings are off).
import { useEffect } from 'react';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { sendPlayer } from '../../features/player/play';

export function useWatchShortcuts({
  active,
  snapshot,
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
  snapshot: PlayerSnapshot | null;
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
          onOsd?.(`−${seekSmall}s`);
          break;
        case 'ArrowRight':
          event.preventDefault();
          void sendPlayer({ seek_by: seekSmall });
          onOsd?.(`+${seekSmall}s`);
          break;
        case 'j':
        case 'J':
          event.preventDefault();
          void sendPlayer({ seek_by: -seekLarge });
          onOsd?.(`−${seekLarge}s`);
          break;
        case 'l':
        case 'L':
          event.preventDefault();
          void sendPlayer({ seek_by: seekLarge });
          onOsd?.(`+${seekLarge}s`);
          break;
        case 'ArrowUp': {
          event.preventDefault();
          const nextVol = Math.min(100, (snapshot?.volume ?? 80) + 5);
          void sendPlayer({ set_volume: nextVol });
          onOsd?.(`${nextVol}%`);
          break;
        }
        case 'ArrowDown': {
          event.preventDefault();
          const nextVol = Math.max(0, (snapshot?.volume ?? 80) - 5);
          void sendPlayer({ set_volume: nextVol });
          onOsd?.(`${nextVol}%`);
          break;
        }
        case 'm':
        case 'M':
          void sendPlayer({ set_muted: !snapshot?.muted });
          break;
        case 's':
        case 'S':
          void sendPlayer({ set_subtitles_visible: !snapshot?.subtitles_visible });
          break;
        case 'z':
        case 'Z': {
          const nextDelay = Number(((snapshot?.subtitle_delay ?? 0) - 0.1).toFixed(2));
          void sendPlayer({ set_subtitle_delay: nextDelay });
          onOsd?.(`${Math.round(nextDelay * 1000)} ms`);
          break;
        }
        case 'x':
        case 'X': {
          const nextDelay = Number(((snapshot?.subtitle_delay ?? 0) + 0.1).toFixed(2));
          void sendPlayer({ set_subtitle_delay: nextDelay });
          onOsd?.(`${nextDelay >= 0 ? '+' : ''}${Math.round(nextDelay * 1000)} ms`);
          break;
        }
        case 'PageUp': {
          const pos = snapshot?.position ?? 0;
          const nextCh = snapshot?.chapters.find((ch) => ch.time > pos + 1);
          if (nextCh) {
            event.preventDefault();
            void sendPlayer({ seek_to: nextCh.time });
            onOsd?.(nextCh.title);
          }
          break;
        }
        case 'PageDown': {
          const pos = snapshot?.position ?? 0;
          const prevCh = snapshot ? [...snapshot.chapters].reverse().find((ch) => ch.time < pos - 2) : undefined;
          if (prevCh) {
            event.preventDefault();
            void sendPlayer({ seek_to: prevCh.time });
            onOsd?.(prevCh.title);
          }
          break;
        }
        case 'f':
        case 'F':
        case 'F11':
          event.preventDefault();
          onToggleFullscreen();
          break;
        case 'n':
        case 'N':
          if (snapshot?.has_next) void sendPlayer('next');
          break;
        case 'I':
          onToggleStats();
          break;
        case '?':
          onToggleShortcuts?.();
          break;
        case '.':
          void sendPlayer('frame_step');
          break;
        case ',':
          void sendPlayer('frame_back_step');
          break;
        case 'Escape':
          if (fullWindow) {
            onExitFullscreen();
          } else {
            onBack();
          }
          break;
        default:
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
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
    snapshot,
  ]);
}
