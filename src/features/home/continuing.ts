// SPDX-License-Identifier: GPL-3.0-or-later
// What can be done with a show that is being watched, and what is said about where it stands.
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ContinueCard } from '../../api/bindings/ContinueCard';
import { useSettings } from '../../app/queries';
import { useDownloadDialog } from '../downloads/dialogStore';
import { play } from '../player/play';
import { useNaming } from '../show/named';
import { showKey } from '../show/show';
import { useShowStore } from '../show/store';
import { timeUntil } from '../time';
import { ahead } from './facts';

export function useContinuingShow(card: ContinueCard) {
  const { t } = useTranslation('home');
  const client = useQueryClient();
  const settings = useSettings();
  const { anilist_id: id, info } = card.show;
  const show = { anilist: id };
  const title = useNaming()(info, card.show.title);
  const chosen = useShowStore((state) => state.modes[showKey(show)]);
  // A started episode is gone on with as it was started. The page's switch is for the others.
  const picked = card.position > 0 ? (card.mode ?? chosen) : (chosen ?? card.mode);
  const mode = picked ?? settings.data?.['playback.mode'] ?? 'sub';
  const episode = card.episode ?? undefined;
  /** Minutes that are left of an episode that was started. */
  const left =
    episode && card.position > 0 && card.duration
      ? Math.max(1, Math.ceil((card.duration - card.position) / 60))
      : undefined;
  const next = ahead(card.awaited);
  const facts = !episode
    ? next
      ? t('waits', { episode: next.episode, when: timeUntil(next.at) })
      : t('waiting')
    : left !== undefined
      ? t('minutes_left', { episode, count: left })
      : card.new
        ? t('new_episode', { episode })
        : t('episode', { episode });
  // An episode that is only known to have aired is not played: the page asks the source.
  const start = episode && card.listed ? () => void play(client, { show, title, episode, mode }, 'resume') : undefined;
  // Offered where playing is: the source was seen to have the episode.
  // The menu is gone by the time the dialog closes: the focus goes to `returnFocus`.
  const download =
    start &&
    ((returnFocus: () => HTMLElement | null) =>
      useDownloadDialog.getState().ask({ show, title, choice: 'unwatched', returnFocus }));

  return { id, info, title, episode, left, facts, start, download };
}
