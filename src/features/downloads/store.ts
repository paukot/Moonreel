// SPDX-License-Identifier: GPL-3.0-or-later
// What the downloads have to say to a screen reader.
import { create } from 'zustand';
import type { CommandError } from '../../api/bindings/CommandError';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';

export type News =
  | { kind: 'completed'; title: string; episode: EpisodeNumber }
  | { kind: 'failed'; title: string; episode: EpisodeNumber; error: CommandError | null }
  | { kind: 'stopped'; error: CommandError };

interface Said {
  news: News;
  /** A region is read again only when what is in it is new. */
  serial: number;
}

interface DownloadsStore {
  polite?: Said;
  assertive?: Said;
  say: (news: News) => void;
}

export const useDownloadsStore = create<DownloadsStore>()((set) => ({
  say: (news) =>
    set((store) => {
      const serial = Math.max(store.polite?.serial ?? 0, store.assertive?.serial ?? 0) + 1;
      return news.kind === 'completed' ? { polite: { news, serial } } : { assertive: { news, serial } };
    }),
}));
