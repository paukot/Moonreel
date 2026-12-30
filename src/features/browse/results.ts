// SPDX-License-Identifier: GPL-3.0-or-later
import { keepPreviousData, queryOptions, useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { useEffect, useEffectEvent, useMemo } from 'react';
import { commands } from '../../api/commands';
import { GENRES_AND_TAGS, KEPT_PAGES } from '../../app/lifetimes';
import { queryOf, type BrowseFilters } from './filters';

const filtersQuery = queryOptions({
  queryKey: ['catalog_filters'],
  queryFn: () => commands.catalog_filters(),
  staleTime: GENRES_AND_TAGS,
});

/** The genres and tags of AniList. */
export const useGenresAndTags = () => useQuery(filtersQuery);

/** The shows that pass, page after page. */
export function useResults(filters: BrowseFilters, { firstPageOnly }: { firstPageOnly: boolean }) {
  const query = queryOf(filters);
  const pages = useInfiniteQuery({
    queryKey: ['catalog_discover', query],
    queryFn: ({ pageParam }) => commands.catalog_discover({ ...query, page: pageParam }),
    initialPageParam: 1,
    getNextPageParam: (last) => (last.has_next_page ? last.current_page + 1 : undefined),
    // A filter that is pressed leaves what is there until the answer comes.
    placeholderData: keepPreviousData,
    staleTime: KEPT_PAGES,
    gcTime: KEPT_PAGES,
  });
  const { data, hasNextPage, isFetching, isPlaceholderData, isFetchNextPageError, fetchNextPage } = pages;

  // A show that moved from one page to the next between two questions comes twice.
  const shows = useMemo(() => {
    const found = new Map(data?.pages.flatMap((page) => page.shows).map((card) => [card.show.anilist_id, card]));
    return data && [...found.values()];
  }, [data]);

  const more = hasNextPage && !firstPageOnly;
  /** Asks for the next page, unless it was refused: then the user asks again. */
  const askOn = () => {
    if (more && !isFetching && !isPlaceholderData && !isFetchNextPageError) void fetchNextPage();
  };
  // A page of a studio may hold none of the shows that pass, with others after it.
  const none = shows?.length === 0;
  const lookFurther = useEffectEvent(askOn);
  useEffect(() => {
    if (none) lookFurther();
  }, [none, data, isFetching]);

  return { ...pages, shows, more, askOn };
}
