// SPDX-License-Identifier: GPL-3.0-or-later
// "Wrong show?": another AniList entry or another source result for the page's show.
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { Rematch } from '../../api/bindings/Rematch';
import type { WantedShow } from '../../api/bindings/WantedShow';
import { commands } from '../../api/commands';
import { adoptShow, moveShow } from './adopt';
import { showKey, showPath } from './show';

export function useRematch(show: WantedShow, done: () => void, newAddress: () => void) {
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
    mutationFn: async (to: Rematch): Promise<WantedShow> => {
      if (!('local' in show && 'anilist' in to)) return commands.catalog_rematch(show, to);
      // A show without an AniList ID is a folder of the library, and so is what is matched.
      await commands.local_group_match(show.local, to.anilist);
      return to;
    },
    // Also when the page has gone meanwhile: what is held of the shows is old either way.
    onSuccess: async (answer, to) => {
      done();
      const same = showKey(answer) === showKey(show);
      if (same) {
        newAddress();
        void client.invalidateQueries({ queryKey: ['catalog_show', showKey(show)] });
        return;
      }
      if ('anilist' in to) {
        // A show without an ID was given one: its page follows that by itself.
        if ('local' in show) return adoptShow(client, show.local, to.anilist);
        moveShow(client, show, answer);
      }
      if (standing.current !== showPath(show)) return;
      await navigate(showPath(answer), { replace: true });
      client.removeQueries({ queryKey: ['catalog_show', showKey(show)], type: 'inactive' });
    },
  });
}
