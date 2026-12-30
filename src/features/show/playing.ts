// SPDX-License-Identifier: GPL-3.0-or-later
// The Play control of a show outside its page: which episode it plays, and what it says.
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { NextEpisode } from '../../api/bindings/NextEpisode';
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

  return {
    title,
    /** Nothing while no file of the next episode is on this computer. */
    play:
      next && next.file_id !== null
        ? {
            label: label(next),
            onClick: () =>
              void play(
                client,
                {
                  show: { anilist: show.anilist_id },
                  title,
                  episode: next.episode,
                  mode: next.mode ?? settings.data?.['playback.mode'] ?? 'sub',
                },
                'resume',
              ),
          }
        : undefined,
  };
}
