// SPDX-License-Identifier: GPL-3.0-or-later
// The mirror of the playback session, and what only the page knows about it.
import { create } from 'zustand';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { Backend } from '../../api/bindings/Backend';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { LocalId } from '../../api/bindings/LocalId';
import type { Mode } from '../../api/bindings/Mode';
import type { NextOffer } from '../../api/bindings/NextOffer';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import type { WantedShow } from '../../api/bindings/WantedShow';

/** An episode that a Play control asks for. */
export interface Wish {
  show: WantedShow;
  title: string;
  episode: EpisodeNumber;
  mode: Mode;
  /** For this play only. Without it the setting decides. */
  backend?: Backend;
  /** The episodes of a range, the one asked for among them. */
  queue?: EpisodeNumber[];
  /** Optional exact `local_files.id` for episode variants, extras, or unmatched files. */
  file_id?: number;
}

interface PlayerState {
  /** Null before the first session. */
  snapshot: PlayerSnapshot | null;
  /** The next episode on offer, and when the offer runs out. */
  offer: (NextOffer & { until: number }) | null;
  /** The session this page started: the host does not say which show a local ID was. */
  asked: { session: number; wish: Wish } | null;
  /** Waits for the answer to the resume question. */
  question: (Wish & { position: number }) | null;
  /** The shows that a resolve has given an AniList ID while this page was open. */
  named: Partial<Record<LocalId, AnilistId>>;
}

/** Whether the player in the window has a file, and so a hole in the page to show it through. */
export const playsInWindow = (snapshot: PlayerSnapshot | null) =>
  snapshot?.backend === 'embedded' && snapshot.state !== 'idle' && snapshot.state !== 'error';

export const usePlayerStore = create<PlayerState>()(() => ({
  snapshot: null,
  offer: null,
  asked: null,
  question: null,
  named: {},
}));
