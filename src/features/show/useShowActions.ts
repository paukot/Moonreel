// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page has the host keep about a show. A show without an AniList ID is
// identified first, since nothing is kept for one (docs/08, Shows that are not identified
// yet).
import { useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { showToast } from '../../components/ui/toasts';
import { adoptShow } from './adopt';
import { showKey } from './show';
import { useShowStore } from './store';

/** `match` opens the page's "Wrong show?", where the show can be named by hand. */
export function useShowActions(show: WantedShow, match?: () => void) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  const [identifying, setIdentifying] = useState(false);
  // One answer for all that is asked while it is under way.
  const pending = useRef<Promise<AnilistId>>(undefined);

  async function identified(): Promise<AnilistId> {
    if ('anilist' in show) return show.anilist;
    const local = show.local;
    pending.current ??= (async () => {
      setIdentifying(true);
      try {
        const id = await commands.catalog_identify(local);
        adoptShow(client, local, id);
        return id;
      } catch (error) {
        pending.current = undefined;
        throw error;
      } finally {
        setIdentifying(false);
      }
    })();
    return pending.current;
  }

  async function keep(change: (id: AnilistId) => Promise<unknown>): Promise<void> {
    try {
      await change(await identified());
    } catch (error) {
      const failed = toIpcError(error);
      const { title, body } = errorText(failed);
      const action =
        match && failed.code === 'catalog.not_identified'
          ? { label: t('match_to_anilist'), onClick: match }
          : undefined;
      showToast({ level: 'danger', title, message: body, action });
    }
  }

  return {
    identifying,
    setStatus: (status: LibraryStatus) => void keep((id) => commands.library_set_entry(id, { status })),
    remove: (forgetProgress: boolean) =>
      void keep((id) => commands.library_remove(id, { forget_progress: forgetProgress })),
    mark: (episodes: EpisodeNumber[], watched: boolean) =>
      void keep((id) => {
        // What the user takes the mark from is not offered back.
        if (!watched) useShowStore.getState().decline(showKey({ anilist: id }), episodes);
        return commands.progress_set(id, episodes, watched);
      }),
  };
}
