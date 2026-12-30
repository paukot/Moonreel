// SPDX-License-Identifier: GPL-3.0-or-later
// "Play next" and "Add to queue" in the menu of an episode or a card.
import { ListEnd, ListStart } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { QueueItem } from '../../api/bindings/QueueItem';
import { MenuItem } from '../../components/ui/Menu';
import { showToast } from '../../components/ui/toasts';
import { sendPlayer } from './play';
import { MOST_QUEUED, useTakesQueue } from './queue';
import { usePlayerStore } from './store';

/** Nothing while nothing plays: there is no queue without a session. */
export function QueueItems({ item }: { item: QueueItem }) {
  const { t } = useTranslation('player');
  if (!useTakesQueue()) return null;
  const send = (command: 'queue_next' | 'queue_last', said: string) => {
    // The host says so where there is no room.
    const room = (usePlayerStore.getState().snapshot?.queue.length ?? 0) < MOST_QUEUED;
    void sendPlayer(command === 'queue_next' ? { queue_next: [item] } : { queue_last: [item] });
    if (room) showToast({ level: 'info', message: said });
  };
  const said = { show: item.title, episode: item.episode };
  return (
    <>
      <MenuItem icon={<ListStart />} onClick={() => send('queue_next', t('queue.is_next', said))}>
        {t('queue.play_next')}
      </MenuItem>
      <MenuItem icon={<ListEnd />} onClick={() => send('queue_last', t('queue.is_added', said))}>
        {t('queue.add')}
      </MenuItem>
    </>
  );
}
