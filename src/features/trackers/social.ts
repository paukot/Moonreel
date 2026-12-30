// SPDX-License-Identifier: GPL-3.0-or-later
// The activity of those an AniList user follows, and who they are. Neither the host nor the page
// asks for it by itself.
import { useInfiniteQuery, useMutation, useQueryClient, type InfiniteData } from '@tanstack/react-query';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { ActivityLikes } from '../../api/bindings/ActivityLikes';
import type { ActivityPage } from '../../api/bindings/ActivityPage';
import type { AnilistActivity } from '../../api/bindings/AnilistActivity';
import type { AnilistPerson } from '../../api/bindings/AnilistPerson';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { ASKED_ANEW, UNTIL_TOLD } from '../../app/lifetimes';
import { showToast } from '../../components/ui/toasts';
import { TRACKER_NAMES, trackerErrorText } from './names';
import { ACTIVITY, FOLLOWING } from './queries';

export interface Pages<T> {
  /** Nothing until the first page is there. */
  items: T[] | undefined;
  goesOn: boolean;
  error: Error | null;
  isFetching: boolean;
  isFetchingNextPage: boolean;
  /** Asks for the next page, unless it was refused: then the user asks again. */
  askOn: () => void;
  again: () => void;
}

function usePages<P extends { has_next_page: boolean }, T>(
  queryKey: readonly string[],
  ask: (page: number) => Promise<P>,
  read: (page: P) => T[],
  idOf: (item: T) => string | number,
): Pages<T> {
  const asked = useInfiniteQuery({
    queryKey,
    queryFn: ({ pageParam }) => ask(pageParam),
    initialPageParam: 1,
    getNextPageParam: (last, _all, page) => (last.has_next_page ? page + 1 : undefined),
    // Coming back soon finds the list as it was, and later a new one: reading a long one again would
    // ask for all of its pages.
    staleTime: UNTIL_TOLD,
    gcTime: ASKED_ANEW,
  });
  const { data, error, hasNextPage, isFetching, isFetchingNextPage, isFetchNextPageError } = asked;
  // What is new moves the others on, some to a page that is read later.
  const items = useMemo(
    () => data && [...new Map(data.pages.flatMap(read).map((item) => [idOf(item), item])).values()],
    [data, read, idOf],
  );
  return {
    items,
    goesOn: hasNextPage,
    error,
    isFetching,
    isFetchingNextPage,
    askOn: () => {
      if (hasNextPage && !isFetching && !isFetchNextPageError) void asked.fetchNextPage();
    },
    again: () => void (data ? asked.fetchNextPage() : asked.refetch()),
  };
}

const activitiesOf = (page: ActivityPage) => page.activities;
const idOfActivity = ({ id }: AnilistActivity) => id;
export const useActivity = () => usePages(ACTIVITY, commands.trackers_activity, activitiesOf, idOfActivity);

const peopleOf = ({ people }: { people: AnilistPerson[] }) => people;
const nameOf = ({ name }: AnilistPerson) => name;
export const useFollowing = () => usePages(FOLLOWING, commands.trackers_following, peopleOf, nameOf);

/** Likes an activity, or takes that back. It shows at once, and as AniList has it after that. */
export function useLike(): (activity: AnilistActivity) => void {
  const { t } = useTranslation(['nav', 'common']);
  const client = useQueryClient();
  const put = (id: number, likes: ActivityLikes) =>
    client.setQueryData<InfiniteData<ActivityPage>>(
      ACTIVITY,
      (was) =>
        was && {
          ...was,
          pages: was.pages.map((page) => ({
            ...page,
            activities: page.activities.map((one) => (one.id === id ? { ...one, likes } : one)),
          })),
        },
    );
  const { mutate, isPending } = useMutation({
    mutationFn: ({ id, likes }: AnilistActivity) => commands.trackers_like(id, !likes.own),
    onMutate: ({ id, likes }) => {
      put(id, { own: !likes.own, count: Math.max(0, likes.count + (likes.own ? -1 : 1)) });
    },
    onSuccess: (likes, { id }) => put(id, likes),
    onError: (error, { id, likes }) => {
      put(id, likes);
      const { title, body } = trackerErrorText(toIpcError(error), t(TRACKER_NAMES.anilist));
      showToast({ level: 'danger', title, message: body });
    },
  });
  return (activity) => {
    if (!isPending) mutate(activity);
  };
}
