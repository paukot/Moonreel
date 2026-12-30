// SPDX-License-Identifier: GPL-3.0-or-later
// The Play control of a show outside its page: which episode it plays, and what it says.
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { NextEpisode } from '../../api/bindings/NextEpisode';
import type { QueueItem } from '../../api/bindings/QueueItem';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { useSettings } from '../../app/queries';
import { play } from '../player/play';
import { useNaming } from './named';

export function useNextEpisode({ show, next }: Pick<ShowCard, 'show' | 'next'>) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  const settings = useSettings();
  const title = useNaming()(show.info, show.title);
  const film = show.info?.format === 'MOVIE';

  /** "Resume episode 7". A film has no episodes to speak of. */
  function label({ episode, position }: Pick<NextEpisode, 'episode' | 'position'>) {
    if (position > 0) return film ? t('resume_film') : t('resume_episode', { episode });
    return film ? t('play_nothing') : t('play_episode', { episode });
  }

  const item: QueueItem | undefined =
    next && next.file_id !== null
      ? {
          show: { anilist: show.anilist_id },
          title,
          episode: next.episode,
          mode: next.mode ?? settings.data?.['playback.mode'] ?? 'sub',
          file_id: next.file_id,
        }
      : undefined;

  return {
    title,
    /** For the queue. Nothing where there is nothing to play. */
    item,
    /** Nothing while no file of the next episode is on this computer. */
    play:
      next && item
        ? {
            label: label(next),
            onClick: () =>
              void play(client, { show: item.show, title, episode: item.episode, mode: item.mode }, 'resume'),
          }
        : undefined,
  };
}
