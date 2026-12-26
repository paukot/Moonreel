// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { createQueryClient } from '../../app/queryClient';
import { usePlayerStore } from '../player/store';
import { adoptShow } from './adopt';
import { showKey } from './show';
import { useShowStore } from './store';

it("moves what the page holds of a show to its new name, the session's show too", () => {
  const from = showKey({ local: 7 });
  const to = showKey({ anilist: 5 });
  const shows = useShowStore.getState();
  shows.setMode(from, 'dub');
  shows.setRange(from, 3);
  shows.setDubMissing(from, true);
  const wish = { show: { local: 7 }, title: 'Paper Harbour', episode: '1', mode: 'dub' as const };
  usePlayerStore.setState({ asked: { session: 1, wish } });

  adoptShow(createQueryClient(), 7, 5);

  const { modes, ranges, dubMissing } = useShowStore.getState();
  expect([modes[to], ranges[to], dubMissing[to]]).toEqual(['dub', 3, true]);
  expect(usePlayerStore.getState().asked?.wish.show).toEqual({ anilist: 5 });
});
