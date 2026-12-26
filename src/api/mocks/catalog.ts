// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { WantedShow } from '../bindings/WantedShow';
import { searchFixture } from './engine';

/** The first show: one episode watched, the next one stopped in the middle. */
export const progressFixture: CatalogEpisode[] = [
  { episode: '2', position: 42, duration: 90, watched: false, resume_at: 42 },
  { episode: '1', position: 88, duration: 90, watched: true, resume_at: null },
];

export function catalogFixture(show: WantedShow): CatalogShow {
  const found = searchFixture.find((result) =>
    'anilist' in show ? result.anilist_id === show.anilist : result.local_id === show.local,
  );
  return {
    anilist_id: 'anilist' in show ? show.anilist : null,
    local_id: 'local' in show ? show.local : null,
    title: found?.title ?? '',
    source_ref: found?.source_ref ?? null,
    episodes: 'anilist' in show && show.anilist === 1 ? progressFixture : [],
  };
}
