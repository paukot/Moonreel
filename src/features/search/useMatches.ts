// SPDX-License-Identifier: GPL-3.0-or-later
// What AniList has for each result of a search (docs/02, Search; docs/08, Rate limit).
import { hashKey, type QueryClient, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import type { MatchedResult } from '../../api/bindings/MatchedResult';
import type { SourceShow } from '../../api/bindings/SourceShow';
import { commands } from '../../api/commands';

/** The titles the host looks up in one call (crates/catalog/src/results.rs). */
const TITLES_A_CALL = 20;
/** Between two calls of it, while it is not complete. */
const MATCH_AGAIN_MS = 1000;
/** The pauses of AniList that one visit of a list waits out. */
const PAUSES_A_VISIT = 3;

const NAME = 'catalog_match_results';

/** All that the match of a result depends on. */
const about = (show: SourceShow) => JSON.stringify([show.source_ref, show.title, show.anilist_id, show.local_id]);

interface Matches {
  /** By `about` of the result. */
  by: Record<string, MatchedResult>;
  complete: boolean;
  retryAfterS: number | null;
}

const tells = (match: MatchedResult) => match.show !== null || match.outcome === 'hidden';

/** What the answers so far, to this list or to another, have told about these results. */
function told(client: QueryClient, asked: string[]) {
  const by: Record<string, MatchedResult> = {};
  for (const [, matches] of client.getQueriesData<Matches>({ queryKey: [NAME] })) {
    for (const one of asked) {
      const match = matches?.by[one];
      if (match && tells(match)) by[one] = match;
    }
  }
  return by;
}

/**
 * What AniList has for each result, in the order of `results`. It is asked for after the
 * results are on screen, and again while it has not got through all of them: on each visit as
 * often as the list takes, and after a pause of AniList once that is over.
 */
export function useMatches(results: SourceShow[] | undefined): (MatchedResult | undefined)[] | undefined {
  const client = useQueryClient();
  const calls = Math.ceil((results?.length ?? 0) / TITLES_A_CALL) + 1;
  const asked = results?.map(about) ?? [];
  const queryKey = [NAME, asked];
  const hash = hashKey(queryKey);
  // The calls made for the list on screen, and the pauses it waited out.
  const [counted] = useState(() => new Map<string, { made: number; paused: number }>());
  const callsOf = () => {
    const own = counted.get(hash) ?? { made: 0, paused: 0 };
    counted.set(hash, own);
    return own;
  };
  // Only the list on screen is counted: one that comes back starts from none.
  useEffect(() => {
    for (const other of counted.keys()) if (other !== hash) counted.delete(other);
  }, [counted, hash]);

  const { data } = useQuery({
    queryKey,
    queryFn: async (): Promise<Matches> => {
      const own = callsOf();
      own.made += 1;
      const answer = await commands.catalog_match_results(results!);
      // A pause is waited out, and is not one of the tries.
      if (answer.retry_after_s !== null) {
        own.made -= 1;
        own.paused += 1;
      }
      // An incomplete answer says nothing of what it did not get to.
      const before = answer.complete ? {} : told(client, asked);
      const by = answer.results.map((match, at) => [asked[at], tells(match) ? match : (before[asked[at]!] ?? match)]);
      return { by: Object.fromEntries(by), complete: answer.complete, retryAfterS: answer.retry_after_s };
    },
    enabled: asked.length > 0,
    // What is known of a result stays on screen while the list is asked about anew.
    placeholderData: () => {
      const by = told(client, asked);
      return Object.keys(by).length ? { by, complete: true, retryAfterS: null } : undefined;
    },
    refetchInterval: ({ state }) => {
      if (!state.data || state.data.complete) return false;
      const { made, paused } = callsOf();
      const { retryAfterS } = state.data;
      // Neither goes on for ever: AniList may be out of reach, and then it stays so.
      if (retryAfterS !== null) return paused <= PAUSES_A_VISIT ? retryAfterS * 1000 : false;
      return made < calls ? MATCH_AGAIN_MS : false;
    },
  });
  return data && asked.map((one) => data.by[one]);
}
