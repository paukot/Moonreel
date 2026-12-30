// SPDX-License-Identifier: GPL-3.0-or-later
// Theater-mode quick action bar below the WatchScreen video stage.
import { FastForward, Keyboard, LightbulbOff, SkipBack, SkipForward } from 'lucide-react';
import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '../../components/ui/cn';
import { sendPlayer } from '../../features/player/play';

export const WatchQuickBar = memo(function WatchQuickBar({
  autoSkip,
  autoNext,
  lightsOff,
  hasPrevious,
  hasNext,
  dimClassName,
  onToggleAutoSkip,
  onToggleAutoNext,
  onToggleLightsOff,
  onToggleShortcuts,
}: {
  autoSkip: boolean;
  autoNext: boolean;
  lightsOff: boolean;
  hasPrevious: boolean;
  hasNext: boolean;
  dimClassName: string;
  onToggleAutoSkip: () => void;
  onToggleAutoNext: () => void;
  onToggleLightsOff: () => void;
  onToggleShortcuts: () => void;
}) {
  const { t } = useTranslation('player');

  return (
    <div
      className={cn(
        'flex flex-wrap items-center justify-between gap-3 border-t border-border/60 bg-surface-2 px-4 py-1.5 text-caption',
        dimClassName,
      )}
    >
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          aria-pressed={autoSkip}
          onClick={onToggleAutoSkip}
          className={cn(
            'flex min-h-9 items-center gap-1.5 rounded-full px-3 transition-colors duration-(--duration-fast) controller:min-h-12',
            autoSkip ? 'bg-accent-subtle text-accent' : 'text-text-secondary hover:bg-surface-3 hover:text-text',
          )}
        >
          <FastForward className="size-3.5" aria-hidden="true" />
          <span>{t('overlay.auto_skip')}</span>
        </button>
        <button
          type="button"
          aria-pressed={autoNext}
          onClick={onToggleAutoNext}
          className={cn(
            'flex min-h-9 items-center gap-1.5 rounded-full px-3 transition-colors duration-(--duration-fast) controller:min-h-12',
            autoNext ? 'bg-accent-subtle text-accent' : 'text-text-secondary hover:bg-surface-3 hover:text-text',
          )}
        >
          <SkipForward className="size-3.5" aria-hidden="true" />
          <span>{t('overlay.auto_next')}</span>
        </button>
        <button
          type="button"
          aria-pressed={lightsOff}
          onClick={onToggleLightsOff}
          className={cn(
            'flex min-h-9 items-center gap-1.5 rounded-full px-3 transition-colors duration-(--duration-fast) controller:min-h-12',
            lightsOff ? 'bg-accent-subtle text-accent' : 'text-text-secondary hover:bg-surface-3 hover:text-text',
          )}
        >
          <LightbulbOff className="size-3.5" aria-hidden="true" />
          <span>{t('overlay.lights_off')}</span>
        </button>
        <button
          type="button"
          onClick={onToggleShortcuts}
          className="flex min-h-9 items-center gap-1.5 rounded-full px-3 text-text-secondary transition-colors duration-(--duration-fast) hover:bg-surface-3 hover:text-text controller:min-h-12"
        >
          <Keyboard className="size-3.5" aria-hidden="true" />
          <span>{t('overlay.shortcuts')}</span>
        </button>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          disabled={!hasPrevious}
          onClick={() => void sendPlayer('previous')}
          className="flex min-h-9 items-center gap-1 rounded-full px-3 text-text-secondary transition-colors duration-(--duration-fast) hover:bg-surface-3 hover:text-text disabled:pointer-events-none disabled:opacity-40 controller:min-h-12"
        >
          <SkipBack className="size-3.5" aria-hidden="true" />
          <span>{t('overlay.prev_short')}</span>
        </button>
        <button
          type="button"
          disabled={!hasNext}
          onClick={() => void sendPlayer('next')}
          className="flex min-h-9 items-center gap-1 rounded-full px-3 text-text-secondary transition-colors duration-(--duration-fast) hover:bg-surface-3 hover:text-text disabled:pointer-events-none disabled:opacity-40 controller:min-h-12"
        >
          <span>{t('overlay.next_short')}</span>
          <SkipForward className="size-3.5" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
});
