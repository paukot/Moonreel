// SPDX-License-Identifier: GPL-3.0-or-later
// What Home reads. The two halves are queries of their own, so that AniList being away takes
// nothing from what is on this computer.
import { queryOptions, useQuery } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { create } from 'zustand';
import { commands } from '../../api/commands';
import { useHeldError } from '../../components/useHeldError';
import { useCatalogRefresh } from '../catalog/useCatalogRefresh';

const homeLocalQuery = queryOptions({
  queryKey: ['catalog_home', 'local'],
  queryFn: () => commands.catalog_home('local'),
});

// How long one timer waits at most: a browser timer cannot be set for weeks ahead, and does
// not count the time the computer slept.
const LOOK_AGAIN_MS = 60_000;

/**
 * What is on this computer. It is read again when an airing that a card waits for is reached,
 * since nothing from the host says so. Each airing is read for once.
 */
export function useContinuing() {
  const local = useQuery(homeLocalQuery);
  const { data, dataUpdatedAt, errorUpdatedAt, refetch } = local;
  const readFor = useRef(new Set<number>());
  useEffect(() => {
    const next = Math.min(
      ...(data?.continue_watching ?? []).flatMap(({ awaited }) =>
        awaited && !readFor.current.has(awaited.at) ? [awaited.at] : [],
      ),
    );
    if (next === Infinity) return;
    let timer: ReturnType<typeof setTimeout>;
    const wait = () => {
      const left = next * 1000 - Date.now();
      if (left > 0) {
        timer = setTimeout(wait, Math.min(left, LOOK_AGAIN_MS));
        return;
      }
      readFor.current.add(next);
      void refetch();
    };
    wait();
    return () => clearTimeout(timer);
    // The times of the reads too: after one that changed nothing, the next airing is waited for.
  }, [data, dataUpdatedAt, errorUpdatedAt, refetch]);
  return local;
}

export const homeListingsQuery = queryOptions({
  queryKey: ['catalog_home', 'listings'],
  queryFn: () => commands.catalog_home('listings'),
});

/**
 * The trending and season lists as they are cached, with AniList asked beside them when they are
 * old. `asking` while something may still come for a list that is empty.
 */
export function useListings() {
  const listings = useQuery(homeListingsQuery);
  const data = listings.data;
  const due = !!data && (data.season.stale || data.trending.stale);
  const refresh = useCatalogRefresh({
    id: 'home',
    due,
    ask: () => commands.catalog_home('listings', true),
    // Both halves: what a list says of a show is also on the cards of what is on this computer.
    cached: ['catalog_home'],
  });
  const held = useHeldError(listings);
  const failed = refresh.failed ?? (data ? null : held);
  return {
    data,
    failed,
    asking: listings.isPending || (due && !refresh.isFetchedAfterMount),
    retrying: refresh.isFetching || listings.isFetching,
    retry: () => void (data ? refresh.refetch() : listings.refetch()),
  };
}

/** The day the season rail is filtered by, a `Date.getDay` number as text, or `all`. */
export const useHomeStore = create<{ day: string }>(() => ({ day: 'all' }));
