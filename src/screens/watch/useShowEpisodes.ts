// SPDX-License-Identifier: GPL-3.0-or-later
// The episodes of a show that are on this computer, and what is known of them.
import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { localShowFilesQuery } from '../../features/local/queries';
import { filesByEpisode, wordsByEpisode } from '../../features/show/episodes';
import { catalogQuery, episodeMetadataQuery } from '../../features/show/show';
import type { WatchEpisodeEntry } from './WatchEpisodesSidebar';

export function useShowEpisodes(id: AnilistId | null) {
  const enabled = id !== null;
  const files = useQuery({ ...localShowFilesQuery(id ?? 0), enabled }).data;
  const catalog = useQuery({ ...catalogQuery({ anilist: id ?? 0 }), enabled }).data;
  const details = useQuery({ ...episodeMetadataQuery(id ?? 0), enabled }).data;

  const episodes = useMemo<WatchEpisodeEntry[]>(() => {
    const words = wordsByEpisode(catalog?.info, details);
    const airdates = new Map(details?.map((one) => [one.episode, one.airdate]));
    const watched = new Set(catalog?.episodes.filter((one) => one.watched).map((one) => one.episode));
    return [...filesByEpisode(files ?? [])].map(([episode, [file]]) => ({
      fileId: file!.id,
      episode,
      fileName: file!.path.split(/[\\/]/).pop() ?? file!.path,
      title: words.get(episode)?.title ?? null,
      synopsis: words.get(episode)?.synopsis ?? null,
      airdate: airdates.get(episode) ?? null,
      resolution: file!.resolution,
      codec: file!.video_codec,
      audio: file!.audio_tags,
      watched: watched.has(episode),
    }));
  }, [catalog, details, files]);

  return { catalog, episodes };
}
