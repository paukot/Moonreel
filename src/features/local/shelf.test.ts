// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { showCardFixture } from '../../api/mocks/rows';
import {
  arrangeShelf,
  formatsOf,
  isIncomplete,
  NO_SHELF_FILTERS,
  resolutionsOf,
  watchState,
  type NamedLocal,
  type ShelfFilters,
} from './shelf';

const GB = 1_000_000_000;

function local(
  id: number,
  title: string,
  { episodes = 12, total = 12, next = null as number | null, watched = 0, gb = 1, more = {} } = {},
): NamedLocal {
  const card = showCardFixture(id);
  return {
    title,
    card: {
      ...card,
      show: {
        ...card.show,
        title,
        info: { ...card.show.info!, title_english: title, episodes_total: total, next_airing_episode: next },
      },
      status: null,
      next: null,
      availability: { ...showCardFixture(1).availability!, episode_count: episodes, movie_count: 0 },
    },
    makeup: { folders: [{ root_id: 1, bytes: gb * GB }], resolutions: ['1080p'], dual_audio: false, ...more },
    watched,
  };
}

const SHELF = [
  local(1, 'Óscar and the Tide', { episodes: 5, gb: 3 }),
  local(2, 'Beacon', {
    watched: 12,
    gb: 9,
    more: { resolutions: ['2160p', '720p'], folders: [{ root_id: 2, bytes: 9 * GB }] },
  }),
  local(3, 'Airing Still', { episodes: 4, total: 12, next: 5, watched: 2, more: { dual_audio: true } }),
];
const titles = (filters: Partial<ShelfFilters> = {}, sort: Parameters<typeof arrangeShelf>[2] = 'title') =>
  arrangeShelf(SHELF, { ...NO_SHELF_FILTERS, ...filters }, sort, 'en').map(({ title }) => title);

it.each<[Partial<ShelfFilters>, string[]]>([
  [{ text: 'oscar' }, ['Óscar and the Tide']],
  [{ watch: 'finished' }, ['Beacon']],
  [{ watch: 'started' }, ['Airing Still']],
  [{ watch: 'unstarted' }, ['Óscar and the Tide']],
  [{ root: 2 }, ['Beacon']],
  [{ resolutions: ['720p', '480p'] }, ['Beacon']],
  [{ dualAudio: true }, ['Airing Still']],
  [{ incomplete: true }, ['Óscar and the Tide']],
  [{ formats: ['no such'] }, []],
])('keeps what fits %o', (filters, kept) => {
  expect(titles(filters)).toEqual(kept);
});

it('puts the largest first by size, and names in the order of the alphabet', () => {
  expect(titles({}, 'size')).toEqual(['Beacon', 'Óscar and the Tide', 'Airing Still']);
  expect(titles()).toEqual(['Airing Still', 'Beacon', 'Óscar and the Tide']);
});

it('counts only what has come out as missing', () => {
  expect(SHELF.map(isIncomplete)).toEqual([true, false, false]);
  expect(isIncomplete(local(4, 'Unknown length', { total: null as unknown as number }))).toBe(false);
});

it('takes the word of the list for a show that was finished elsewhere', () => {
  const show = local(1, 'Seen elsewhere');
  expect(watchState({ ...show, card: { ...show.card, status: 'completed' } })).toBe('finished');
});

it('offers the resolutions and formats that are there', () => {
  expect(resolutionsOf(SHELF)).toEqual(['2160p', '1080p', '720p']);
  const format = SHELF[0]!.card.show.info!.format!;
  expect(formatsOf(SHELF, ['none', format])).toContain(format);
});
