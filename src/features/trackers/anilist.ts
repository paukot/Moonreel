// SPDX-License-Identifier: GPL-3.0-or-later
// What an AniList account adds beside the list (docs/08, The AniList account). None of it is asked
// for without one.
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { FavouriteKind } from '../../api/bindings/FavouriteKind';
import type { ShowOnAnilist } from '../../api/bindings/ShowOnAnilist';
import type { Vote } from '../../api/bindings/Vote';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { KEPT_PAGES, UNTIL_TOLD } from '../../app/lifetimes';
import { showToast } from '../../components/ui/toasts';
import { TRACKER_NAMES, trackerErrorText } from './names';
import { FAVOURITES, ON_ANILIST, PROFILE, trackerAccountsQuery } from './queries';

export const useAnilistAccount = () =>
  useQuery(trackerAccountsQuery).data?.find(({ tracker }) => tracker === 'anilist');

/** The host keeps the answer for an hour. */
export const profileQuery = queryOptions({
  queryKey: PROFILE,
  queryFn: () => commands.trackers_profile(),
  staleTime: KEPT_PAGES,
});

export const favouritesQuery = queryOptions({
  queryKey: FAVOURITES,
  queryFn: () => commands.trackers_favourites(),
  staleTime: UNTIL_TOLD,
});

const showOnAnilistQuery = (show: AnilistId) =>
  queryOptions({
    queryKey: [...ON_ANILIST, show],
    queryFn: () => commands.trackers_show(show),
    staleTime: KEPT_PAGES,
  });

/** What the account has to do with a show. */
export function useShowOnAnilist(show: AnilistId) {
  const account = useAnilistAccount();
  return useQuery({ ...showOnAnilistQuery(show), enabled: account !== undefined });
}

/** The newest notifications. The host tells AniList that they have been seen, so the bell is told too. */
export const anilistNoticesQuery = queryOptions({
  queryKey: ['trackers_notifications'],
  queryFn: async ({ client }) => {
    const notices = await commands.trackers_notifications();
    client.setQueryData(trackerAccountsQuery.queryKey, (accounts) =>
      accounts?.map((one) => (one.tracker === 'anilist' ? { ...one, unread: 0 } : one)),
    );
    return notices;
  },
});

function useSayWhy() {
  const { t } = useTranslation(['nav', 'common']);
  return (error: unknown) => {
    const { title, body } = trackerErrorText(toIpcError(error), t(TRACKER_NAMES.anilist));
    showToast({ level: 'danger', title, message: body });
  };
}

/** Whether something is a favourite, and what turns that round. Nothing without an account. */
export function useFavourite(kind: FavouriteKind, id: number) {
  const client = useQueryClient();
  const sayWhy = useSayWhy();
  const account = useAnilistAccount();
  const favourites = useQuery({ ...favouritesQuery, enabled: account !== undefined }).data;
  const turn = useMutation({
    mutationFn: (on: boolean) => commands.trackers_set_favourite(kind, id, on),
    onError: sayWhy,
    onSettled: () => {
      void client.invalidateQueries({ queryKey: ['catalog_rows'] });
      return client.invalidateQueries({ queryKey: FAVOURITES });
    },
  });
  if (!account || !favourites) return undefined;
  const on = turn.isPending ? turn.variables : favourites.some((one) => one.kind === kind && one.id === id);
  return { on, turn: () => !turn.isPending && turn.mutate(!on) };
}

/** What the user says of one show as a recommendation beside another. */
export function useRecommendation(show: AnilistId, recommended: AnilistId) {
  const client = useQueryClient();
  const sayWhy = useSayWhy();
  const said = useShowOnAnilist(show).data;
  const vote = useMutation({
    mutationFn: (next: Vote) => commands.trackers_recommend(show, recommended, next),
    onSuccess: (_, next) =>
      client.setQueryData<ShowOnAnilist>(
        showOnAnilistQuery(show).queryKey,
        (was) =>
          was && {
            ...was,
            votes: [
              ...was.votes.filter(({ anilist_id }) => anilist_id !== recommended),
              { anilist_id: recommended, vote: next },
            ],
          },
      ),
    onError: sayWhy,
  });
  if (!said) return undefined;
  return {
    vote: said.votes.find(({ anilist_id }) => anilist_id === recommended)?.vote ?? 'none',
    say: vote.mutate,
  };
}
