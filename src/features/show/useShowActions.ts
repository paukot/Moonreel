// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page has the host keep about a show. A show without an AniList ID is
// identified first, since nothing is kept for one (docs/08, Shows that are not identified
// yet).
import { useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { CommandError } from '../../api/bindings/CommandError';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LibraryPatch } from '../../api/bindings/LibraryPatch';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { showToast, toastManager } from '../../components/ui/toasts';
import { adoptShow } from './adopt';
import { showKey, showPath } from './show';
import { useShowStore } from './store';

export function useShowActions(show: WantedShow) {
  const { t } = useTranslation('show');
  const client = useQueryClient();
  const navigate = useNavigate();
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

  /** Opens "Wrong show?", where a show that cannot be identified is named by hand. */
  function match() {
    const { page } = useShowStore.getState();
    if (page?.show === showKey(show)) page.askMatch();
    else void navigate(showPath(show), { state: { checkMatch: true } });
  }

  /** Nothing once it is kept. Else why not, and `tell` says so by a toast. */
  async function attempt(change: (id: AnilistId) => Promise<unknown>) {
    try {
      await change(await identified());
    } catch (error) {
      const failed = toIpcError(error);
      return { error: failed, tell: () => tell(failed) };
    }
  }

  const keep = async (change: (id: AnilistId) => Promise<unknown>) => (await attempt(change))?.tell();

  function tell(failed: CommandError) {
    const { title, body } = errorText(failed);
    // The toast stays until it is dismissed, so its button works from wherever it is pressed.
    const action =
      failed.code === 'catalog.not_identified'
        ? {
            label: t('match_to_anilist'),
            onClick: () => {
              toastManager.close(toast);
              match();
            },
          }
        : undefined;
    const toast: string = showToast({ level: 'danger', title, message: body, action });
  }

  return {
    identifying,
    /** The show's AniList ID, which it is given first where it has none. */
    identified,
    /** Where a show that cannot be identified is named by hand. */
    match,
    /** For a dialog, which has a better place than a toast to say why not. */
    change: (patch: LibraryPatch) => attempt((id) => commands.library_set_entry(id, patch)),
    setStatus: (status: LibraryStatus) => void keep((id) => commands.library_set_entry(id, { status })),
    remove: (forgetProgress: boolean) =>
      void keep((id) => commands.library_remove(id, { forget_progress: forgetProgress, also_on_trackers: false })),
    mark: (episodes: EpisodeNumber[], watched: boolean) =>
      void keep((id) => {
        // What the user takes the mark from is not offered back.
        if (!watched) useShowStore.getState().decline(showKey({ anilist: id }), episodes);
        return commands.progress_set(id, episodes, watched);
      }),
  };
}
