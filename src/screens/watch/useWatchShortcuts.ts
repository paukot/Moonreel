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
    onToggleFullscreen,
    onToggleStats,
    revealControls,
    seekLarge,
    seekSmall,
    snapshot,
  ]);
}
