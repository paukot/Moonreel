// SPDX-License-Identifier: GPL-3.0-or-later
// Floating 320x180 overlay controls aligned with the native GtkGLArea mini-player slot
// (docs/05-player.md, Player UI).
import { Maximize2, Pause, Play, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import { IconButton } from '../../components/ui/IconButton';
import { sendPlayer } from './play';
import { usePlayerStore } from './store';

export function MiniPlayer() {
  const { t } = useTranslation('player');
  const navigate = useNavigate();
  const snapshot = usePlayerStore((state) => state.snapshot);

  if (!snapshot || snapshot.backend !== 'embedded' || snapshot.state === 'idle') {
    return null;
  }

  const paused = snapshot.paused || snapshot.state === 'paused';

  return (
    <aside
      aria-label={t('overlay.mini_player')}
      className="group shadow-xl fixed end-4 bottom-4 z-30 flex h-[180px] w-80 flex-col justify-between overflow-hidden rounded-lg border border-border-strong bg-transparent"
    >
      <div className="duration-fast flex items-center justify-between gap-2 bg-gradient-to-b from-scrim to-transparent px-3 py-2 text-on-video opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
        <span className="truncate text-caption">{snapshot.title}</span>
        <div className="flex items-center gap-1">
          <IconButton label={t('overlay.expand')} icon={<Maximize2 />} onClick={() => void navigate('/watch')} />
          <IconButton label={t('bar.stop')} icon={<X />} onClick={() => void sendPlayer('stop')} />
        </div>
      </div>

      <div className="duration-fast flex items-center justify-center bg-gradient-to-t from-scrim to-transparent py-2 text-on-video opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100">
        <IconButton
          label={paused ? t('bar.play') : t('bar.pause')}
          icon={paused ? <Play /> : <Pause />}
          onClick={() => void sendPlayer('toggle_pause')}
        />
      </div>
    </aside>
  );
}
