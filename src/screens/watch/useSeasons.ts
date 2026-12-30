// SPDX-License-Identifier: GPL-3.0-or-later
// The seasons of the show that plays which are on this computer, and the one that is looked at.
import { useQueryClient } from '@tanstack/react-query';
import { useCallback, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { QueueItem } from '../../api/bindings/QueueItem';
import { useSettings } from '../../app/queries';
import type { SelectOption } from '../../components/ui/Select';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { play, sendPlayer } from '../../features/player/play';
import { showTitle } from '../../features/show/facts';
import { sameStory } from '../../features/show/relations';
import { useShowEpisodes } from './useShowEpisodes';
import type { WatchEpisodeEntry } from './WatchEpisodesSidebar';

export function useSeasons(snapshot: PlayerSnapshot | null) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const onDisk = useLocalAvailabilityMap();
  const id = snapshot?.anilist_id ?? null;
  const title = snapshot?.title ?? '';
  const mode = snapshot?.mode ?? 'sub';
  const { catalog, episodes: own } = useShowEpisodes(id);

  const [chosen, setChosen] = useState<{ of: AnilistId | null; season: AnilistId }>();
  // Another show that starts to play is looked at first.
  const season = chosen && chosen.of === id ? chosen.season : id;
  const other = useShowEpisodes(season === id ? null : season);

  const seasons = useMemo<SelectOption<number>[]>(() => {
    if (id === null) return [];
    const others = sameStory(catalog?.info?.relations ?? [])
      .filter((one) => onDisk.get(one.anilist_id)?.availability.has_files)
      .map((one) => ({
        value: one.anilist_id,
        label: showTitle({ ...one, title_native: null }, language) ?? t('untitled'),
      }));
    return others.length === 0 ? [] : [{ value: id, label: title }, ...others];
  }, [catalog, id, language, onDisk, t, title]);

  const seasonTitle = seasons.find((one) => one.value === season)?.label ?? title;
  const itemOf = useCallback(
    (entry: WatchEpisodeEntry): QueueItem | undefined =>
      season === null
        ? undefined
        : { show: { anilist: season }, title: seasonTitle, episode: entry.episode, mode, file_id: entry.fileId },
    [mode, season, seasonTitle],
  );
  const playEpisode = useCallback(
    (entry: WatchEpisodeEntry) => {
      if (season === id || season === null) return void sendPlayer({ play_episode: entry.episode });
      void play(client, { show: { anilist: season }, title: seasonTitle, episode: entry.episode, mode }, 'saved');
    },
    [client, id, mode, season, seasonTitle],
  );

  return {
    catalog,
    /** Of the show that plays. */
    own,
    /** Of the season that is looked at. */
    episodes: season === id ? own : other.episodes,
    /** Nothing where there is no other. */
    seasons,
    season,
    chooseSeason: useCallback((next: AnilistId) => setChosen({ of: id, season: next }), [id]),
    itemOf,
    playEpisode,
  };
}
