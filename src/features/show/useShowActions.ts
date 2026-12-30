// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page has the host keep about a show. Nothing is kept for a show without an
// AniList ID: it is matched by hand first.
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { CommandError } from '../../api/bindings/CommandError';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LibraryPatch } from '../../api/bindings/LibraryPatch';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { RemoveOptions } from '../../api/bindings/RemoveOptions';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { showToast } from '../../components/ui/toasts';
import { showKey, showPath } from './show';
import { useShowStore } from './store';

function tell(failed: CommandError) {
  const { title, body } = errorText(failed);
  showToast({ level: 'danger', title, message: body });
}

export function useShowActions(show: WantedShow) {
  const navigate = useNavigate();

  /** Opens "Wrong show?", where a show without an AniList ID is named by hand. */
  function match() {
    const { page } = useShowStore.getState();
    if (page?.show === showKey(show)) page.askMatch();
    else void navigate(showPath(show), { state: { checkMatch: true } });
  }

  /** Nothing once it is kept, or once the match is asked for. Else why not, and `tell` says so by a toast. */
  async function attempt(change: (id: AnilistId) => Promise<unknown>) {
    if (!('anilist' in show)) {
      match();
      return undefined;
    }
    try {
      await change(show.anilist);
    } catch (error) {
      const failed = toIpcError(error);
      return { error: failed, tell: () => tell(failed) };
    }
  }

  const keep = async (change: (id: AnilistId) => Promise<unknown>) => (await attempt(change))?.tell();

  return {
    /** For a dialog, which has a better place than a toast to say why not. */
    change: (patch: LibraryPatch) => attempt((id) => commands.library_set_entry(id, patch)),
    setStatus: (status: LibraryStatus) => void keep((id) => commands.library_set_entry(id, { status })),
    remove: (options: RemoveOptions) => void keep((id) => commands.library_remove(id, options)),
    mark: (episodes: EpisodeNumber[], watched: boolean) =>
      void keep((id) => {
        // What the user takes the mark from is not offered back.
        if (!watched) useShowStore.getState().decline(showKey({ anilist: id }), episodes);
        return commands.progress_set(id, episodes, watched);
      }),
  };
}
