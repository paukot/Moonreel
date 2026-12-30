// SPDX-License-Identifier: GPL-3.0-or-later
// The pages of studios, people and characters: where they are, and what the host has for them.
import { useInfiniteQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import type { ShowCard } from '../../api/bindings/ShowCard';
import type { WorksSort } from '../../api/bindings/WorksSort';
import { commands } from '../../api/commands';
import { GENRES_AND_TAGS } from '../../app/lifetimes';

export const studioPath = (id: number) => `/studio/${id}`;
export const staffPath = (id: number) => `/staff/${id}`;
export const characterPath = (id: number) => `/character/${id}`;

/** AniList's own page of each. */
export const ON_ANILIST = {
  studio: (id: number) => `https://anilist.co/studio/${id}`,
  staff: (id: number) => `https://anilist.co/staff/${id}`,
  character: (id: number) => `https://anilist.co/character/${id}`,
} as const;

const ASK = {
  studio: commands.catalog_studio,
  staff: commands.catalog_staff,
  character: commands.catalog_character,
} as const;

type Kind = keyof typeof ASK;
type PageOf<K extends Kind> = Awaited<ReturnType<(typeof ASK)[K]>>;

const goesOn = (page: PageOf<Kind>): boolean =>
  'studio' in page
    ? page.studio.has_next_page
    : 'staff' in page
      ? page.staff.has_next_page
      : page.character.has_next_page;

/** One of them, with its shows page after page. */
export function useWorks<K extends Kind>(kind: K, id: number, sort: WorksSort) {
  const query = useInfiniteQuery({
    queryKey: [`catalog_${kind}`, id, sort],
    queryFn: ({ pageParam }) => ASK[kind](id, pageParam, sort) as Promise<PageOf<K>>,
    initialPageParam: 1,
    getNextPageParam: (last, _all, page) => (goesOn(last) ? page + 1 : undefined),
    // The host keeps each page for 7 days.
    staleTime: GENRES_AND_TAGS,
    enabled: Number.isInteger(id) && id > 0,
  });
  const { data, hasNextPage, isFetching, isFetchNextPageError, fetchNextPage } = query;
  // A show may be on more than one page.
  const shows = useMemo(
    () => new Map(data?.pages.flatMap((page): ShowCard[] => page.shows).map((card) => [card.show.anilist_id, card])),
    [data],
  );
  /** Asks for the next page, unless it was refused: then the user asks again. */
  const askOn = () => {
    if (hasNextPage && !isFetching && !isFetchNextPageError) void fetchNextPage();
  };
  return { ...query, shows, askOn };
}

/** A show, and what is said below it here: what somebody did for it. */
export interface Work {
  card: ShowCard;
  says?: readonly string[];
}

/** One for each show that is known, in the order they came. What is said more than once is said once. */
export function worksOf(
  roles: readonly { anilist_id: number; says: string | null | undefined }[],
  shows: ReadonlyMap<number, ShowCard>,
): Work[] {
  const found = new Map<number, Set<string>>();
  for (const { anilist_id, says } of roles) {
    const said = found.get(anilist_id) ?? new Set();
    if (says) said.add(says);
    found.set(anilist_id, said);
  }
  return [...found].flatMap(([id, says]) => {
    const card = shows.get(id);
    return card ? [{ card, says: [...says] }] : [];
  });
}
