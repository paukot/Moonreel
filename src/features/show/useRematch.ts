// SPDX-License-Identifier: GPL-3.0-or-later
// "Wrong show?": another AniList entry for the page's show.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { localKeys } from '../local/queries';
import { adoptShow, moveShow } from './adopt';
import { showKey, showPath } from './show';

export function useRematch(show: WantedShow, done: () => void) {
  const client = useQueryClient();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  // Where the page stands, nothing once it is gone: a late answer moves nobody from elsewhere.
  const standing = useRef<string>(undefined);
  useLayoutEffect(() => {
    standing.current = pathname;
    return () => {
      standing.current = undefined;
    };
  }, [pathname]);

  return useMutation({
    // A show without an AniList ID is a folder of the library, and so is what is matched.
    mutationFn: async (to: AnilistId): Promise<unknown> =>
      'local' in show ? commands.local_group_match(show.local, to) : commands.catalog_rematch(show.anilist, to),
    // Also when the page has gone meanwhile: what is held of the shows is old either way.
    onSuccess: async (_, to) => {
      done();
      // A show without an ID was given one: its page follows that by itself.
      if ('local' in show) return adoptShow(client, show.local, to);
      // Its folders are settled with it.
      void client.invalidateQueries({ queryKey: localKeys.unmatched });
      const answer = { anilist: to };
      if (to === show.anilist) {
        void client.invalidateQueries({ queryKey: ['catalog_show', showKey(show)] });
        return;
      }
      moveShow(client, show, answer);
      if (standing.current !== showPath(show)) return;
      await navigate(showPath(answer), { replace: true });
      client.removeQueries({ queryKey: ['catalog_show', showKey(show)], type: 'inactive' });
    },
  });
}
