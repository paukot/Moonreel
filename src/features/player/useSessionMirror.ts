// SPDX-License-Identifier: GPL-3.0-or-later
// Follows the host's session and does what a change in it asks of the page.
import { useQueryClient, type QueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { useLocation, useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { NextOffer } from '../../api/bindings/NextOffer';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { settingsQuery } from '../../app/queries';
import { adoptShow } from '../show/adopt';
import { collectionsQuery, entryQuery } from '../library/queries';
import { isLocal, localKeys } from '../local/queries';
import { catalogQuery, showKey, showPath } from '../show/show';
import { useShowStore } from '../show/store';
import { MISSING } from '../trackers/queries';
import { usePlayerStore } from './store';

/** An offer with the time at which it runs out. */
const running = (offer: NextOffer | null) => offer && { ...offer, until: Date.now() + offer.seconds * 1000 };

/** The wish of the session, if this page started it. */
function wishOf(snapshot: PlayerSnapshot) {
  const { asked } = usePlayerStore.getState();
  return asked?.session === snapshot.session_id ? asked.wish : undefined;
}

/**
 * A resolve gives a show without an AniList ID one, or corrects a match that was wrong
 * (docs/08). The session keeps the request's show, so the page moves it.
 */
function follow(client: QueryClient, snapshot: PlayerSnapshot, corrected: (from: AnilistId, to: AnilistId) => void) {
  const wish = wishOf(snapshot);
  const id = snapshot.anilist_id;
  if (!wish || id === null) return;
  // The local ID is gone from then on.
  if ('local' in wish.show) return adoptShow(client, wish.show.local, id);
  const from = wish.show.anilist;
  if (from === id) return;
  usePlayerStore.setState({ asked: { session: snapshot.session_id, wish: { ...wish, show: { anilist: id } } } });
  useShowStore.getState().rename(showKey(wish.show), showKey({ anilist: id }));
  corrected(from, id);
}

export function useSessionMirror(): void {
  const client = useQueryClient();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const address = useRef(pathname);
  useEffect(() => {
    address.current = pathname;
  }, [pathname]);

  useEffect(() => {
    // Only the page that is open goes over to the other show: the one it was taken for is a
    // show of its own, which a later visit may want.
    const corrected = (from: AnilistId, to: AnilistId) => {
      if (address.current !== showPath({ anilist: from })) return;
      // Another show, and so another page: nothing of this one's is carried over.
      void navigate(showPath({ anilist: to }), { replace: true });
    };
    let alive = true;
    let told = false;
    let openedEmbeddedSession: number | null = null;
    let previousState: PlayerSnapshot['state'] | null = null;
    const take = (snapshot: PlayerSnapshot) => {
      if (!alive) return;
      const stateChanged = previousState !== snapshot.state;
      previousState = snapshot.state;
      usePlayerStore.setState(({ offer }) => ({
        snapshot,
        // A reloaded page has not heard of an offer: the snapshot holds it too.
        offer: snapshot.state === 'ended' ? (offer ?? running(snapshot.next_offer)) : null,
      }));
      follow(client, snapshot, corrected);
      if (snapshot.backend === 'embedded' && snapshot.state !== 'idle' && snapshot.state !== 'error') {
        document.documentElement.dataset.videoActive = 'true';
        if (openedEmbeddedSession !== snapshot.session_id) {
          openedEmbeddedSession = snapshot.session_id;
          if (address.current !== '/watch') {
            void navigate('/watch');
          }
        }
      } else {
        delete document.documentElement.dataset.videoActive;
        if (snapshot.state === 'idle' || snapshot.state === 'error') {
          openedEmbeddedSession = null;
        }
      }
      // A session that is over has stored the volume and the speed it ended at.
      if (stateChanged && (snapshot.state === 'idle' || snapshot.state === 'error')) {
        void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
      }
    };

    const listening = [
      onHostEvent('moonreel://player/state', (snapshot) => {
        told = true;
        take(snapshot);
      }),
      onHostEvent('moonreel://player/next-offer', (offer) => {
        usePlayerStore.setState({ offer: running(offer) });
      }),
      onHostEvent('moonreel://library/changed', ({ anilist_id: id }) => {
        // None names many shows at once, as after a scan or an import.
        if (id) {
          void client.invalidateQueries({ queryKey: catalogQuery({ anilist: id }).queryKey });
          void client.invalidateQueries({ queryKey: entryQuery(id).queryKey });
          void client.invalidateQueries({ queryKey: localKeys.showFiles(id) });
          // "Wrong show?" also moves the files, from a show to another.
          void client.invalidateQueries({ queryKey: localKeys.availability });
          void client.invalidateQueries({ queryKey: localKeys.shows });
        } else {
          void client.invalidateQueries({ queryKey: ['catalog_show'] });
          void client.invalidateQueries({ queryKey: ['library_entry'] });
          void client.invalidateQueries({ predicate: isLocal });
        }
        // The rows of Home, and which there are, are worked out from the same.
        void client.invalidateQueries({ queryKey: ['catalog_rows'] });
        void client.invalidateQueries({ queryKey: ['catalog_taste'] });
        // The cards of Browse and the schedule say what is here and on a list. The host still has their pages, so
        // AniList is not asked.
        void client.invalidateQueries({ queryKey: ['catalog_discover'] });
        void client.invalidateQueries({ queryKey: ['catalog_schedule'] });
        // And so are the lists, the history and the sums over it.
        void client.invalidateQueries({ queryKey: ['library_list'] });
        void client.invalidateQueries({ queryKey: collectionsQuery.queryKey });
        void client.invalidateQueries({ queryKey: MISSING });
        void client.invalidateQueries({ queryKey: ['history_list'] });
        void client.invalidateQueries({ queryKey: ['stats_overview'] });
      }),
    ];
    const failed = (error: unknown) =>
      commands.app_log('warn', `player events not heard: ${String(error)}`).catch(() => undefined);
    for (const listener of listening) listener.catch(failed);
    // A reloaded page finds the session that runs.
    listening[0]
      .then(() => commands.player_state())
      .then((snapshot) => {
        if (alive && !told && snapshot) take(snapshot);
      })
      // Without a player, every Play says why.
      .catch(() => undefined);

    return () => {
      alive = false;
      delete document.documentElement.dataset.videoActive;
      for (const listener of listening) listener.then((stop) => stop()).catch(() => undefined);
    };
  }, [client, navigate]);
}
