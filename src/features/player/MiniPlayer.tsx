// SPDX-License-Identifier: GPL-3.0-or-later
// Floating 320x180 overlay controls aligned with the native GtkGLArea mini-player slot
// (docs/05-player.md, Player UI).
import { Maximize2, Pause, Play, SkipBack, SkipForward, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { IconButton } from '../../components/ui/IconButton';
import { sendPlayer } from './play';
import { usePlayerStore } from './store';

const CLICK_DELAY_MS = 220;

export function MiniPlayer() {
  const { t } = useTranslation('player');
  const navigate = useNavigate();
  const snapshot = usePlayerStore((state) => state.snapshot);
  const clickTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(
    () => () => {
      if (clickTimer.current) clearTimeout(clickTimer.current);
    },
    [],
  );

  if (!snapshot || snapshot.backend !== 'embedded' || snapshot.state === 'idle' || snapshot.state === 'error') {
    return null;
  }

  const paused = snapshot.paused || snapshot.state === 'paused';
  const duration = snapshot.duration ?? 0;
  const progress = duration > 0 ? Math.max(0, Math.min(100, (snapshot.position / duration) * 100)) : 0;

  const handleStageClick = () => {
    if (clickTimer.current) clearTimeout(clickTimer.current);
    clickTimer.current = setTimeout(() => {
      clickTimer.current = null;
      void sendPlayer('toggle_pause');
    }, CLICK_DELAY_MS);
  };

  const handleStageDoubleClick = () => {
    if (clickTimer.current) {
      clearTimeout(clickTimer.current);
      clickTimer.current = null;
    }
    void navigate('/watch');
  };

  return (
    <aside
      data-nav-group="row"
      data-nav-player=""
      aria-label={t('overlay.mini_player')}
      className="group fixed right-4 bottom-4 z-(--z-video) flex h-[180px] w-80 flex-col justify-between overflow-hidden rounded-lg border border-border-strong bg-transparent shadow-dialog"
    >
      <div className="flex items-center justify-between gap-2 bg-linear-to-b from-video/90 via-video/60 to-transparent px-2.5 py-2 text-on-video opacity-0 transition-opacity duration-(--duration-fast) group-focus-within:opacity-100 group-hover:opacity-100">
        <span className="truncate text-caption font-medium">{snapshot.title}</span>
        <div className="flex items-center gap-1">
          <IconButton
            variant="on-video"
            label={t('overlay.expand')}
            icon={<Maximize2 />}
            onClick={() => void navigate('/watch')}
          />
          <IconButton variant="on-video" label={t('bar.stop')} icon={<X />} onClick={() => void sendPlayer('stop')} />
        </div>
      </div>

      {/* Clicking the transparent video region toggles pause; double-clicking expands to /watch. */}
      <div className="flex-1 cursor-pointer" onClick={handleStageClick} onDoubleClick={handleStageDoubleClick} />

      <div className="flex flex-col">
        <div className="flex items-center justify-center gap-1.5 bg-linear-to-t from-video/90 via-video/60 to-transparent px-2.5 py-2 text-on-video opacity-0 transition-opacity duration-(--duration-fast) group-focus-within:opacity-100 group-hover:opacity-100">
          <IconButton
            variant="on-video"
            label={t('bar.previous')}
            icon={<SkipBack />}
            disabled={!snapshot.has_previous}
            onClick={() => void sendPlayer('previous')}
          />
          <IconButton
            variant="on-video"
            label={paused ? t('bar.play') : t('bar.pause')}
            icon={paused ? <Play /> : <Pause />}
            onClick={() => void sendPlayer('toggle_pause')}
          />
          <IconButton
            variant="on-video"
            label={t('bar.next')}
            icon={<SkipForward />}
            disabled={!snapshot.has_next}
            onClick={() => void sendPlayer('next')}
          />
        </div>
        {duration > 0 && (
          <div className="h-1 w-full bg-video/70">
            <div className="h-full bg-accent" style={{ width: `${progress}%` }} />
          </div>
        )}
      </div>
    </aside>
  );
}
