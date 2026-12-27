// SPDX-License-Identifier: GPL-3.0-or-later
// What the downloads have to say to a screen reader.
import { create } from 'zustand';
import type { CommandError } from '../../api/bindings/CommandError';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';

export type News =
  | { kind: 'completed'; title: string; episode: EpisodeNumber }
  | { kind: 'failed'; title: string; episode: EpisodeNumber; error: CommandError | null }
  | { kind: 'stopped'; error: CommandError }
  | { kind: 'moved'; position: number; total: number };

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
      const quiet = news.kind === 'completed' || news.kind === 'moved';
      return quiet ? { polite: { news, serial } } : { assertive: { news, serial } };
    }),
}));
