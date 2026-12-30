// SPDX-License-Identifier: GPL-3.0-or-later
// What waits to be played in this session (docs/05, The queue).
import { X } from 'lucide-react';
import { useRef } from 'react';
import { commands } from '../../api/commands';
import { toastError } from '../../app/toastError';
import { useTranslation } from 'react-i18next';
import type { QueueEntry } from '../../api/bindings/QueueEntry';
import { sendOff } from '../../components/sendOff';
import { Beat } from '../../components/ui/Beat';
import { Button } from '../../components/ui/Button';
import { IconButton } from '../../components/ui/IconButton';
import { useFocusAfter } from '../../components/useHeldFocus';
import { EpisodeFrame } from '../../features/player/EpisodeFrame';
import { sendPlayer } from '../../features/player/play';
import { titleLang } from '../../features/show/facts';

export function QueuePanel({ queue }: { queue: readonly QueueEntry[] }) {
  const { t } = useTranslation('player');
  const panel = useRef<HTMLElement>(null);
  // An entry that is removed takes its button along.
  const holding = useFocusAfter(() => panel.current?.querySelector<HTMLElement>('button'));
  if (queue.length === 0) return null;
  return (
    <section
      ref={panel}
      {...holding}
      aria-labelledby="queue"
      className="flex flex-col rounded-md bg-surface-2 light:border light:border-border"
    >
      <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-2">
        <div className="flex items-baseline gap-2">
          <h2 id="queue" className="text-heading">
            {t('queue.title')}
          </h2>
          <Beat of={queue.length} className="text-caption text-text-muted tabular-nums">
            {queue.length}
          </Beat>
        </div>
        <Button variant="ghost" onClick={() => void sendPlayer('queue_clear')}>
          {t('queue.clear')}
        </Button>
      </div>
      <ol className="flex max-h-96 fade-edges flex-col gap-1 overflow-y-auto p-2">
        {queue.map(({ id, item }) => (
          <li key={id} className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => void sendPlayer({ queue_play: id })}
              className="flex min-w-0 flex-1 items-center gap-3 rounded-sm p-1 text-start hover:bg-surface-3"
            >
              <EpisodeFrame fileId={item.file_id} show={item.show} width={24} className="w-24" />
              <span className="flex min-w-0 flex-col">
                <span className="text-label">{t('overlay.episode', { episode: item.episode })}</span>
                <span
                  lang={titleLang(item.title)}
                  className="line-clamp-2 text-caption wrap-anywhere text-text-secondary"
                >
                  {item.title}
                </span>
              </span>
            </button>
            <IconButton
              label={t('queue.remove', { show: item.title, episode: item.episode })}
              icon={<X />}
              onClick={(event) => {
                sendOff(event.currentTarget.closest('li'), () => commands.player_command({ queue_remove: id })).catch(
                  toastError,
                );
              }}
            />
          </li>
        ))}
      </ol>
    </section>
  );
}
