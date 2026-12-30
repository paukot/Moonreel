// SPDX-License-Identifier: GPL-3.0-or-later
// What the gallery fills its components with. It stands in for data of the source and of
// the person, so it is not in the locale files. `worst` is what tends to break a layout.

export const DATA = {
  demo: {
    title: 'The Lighthouse at Low Tide',
    facts: 'Ep 7, 12 min left',
    short: 'Play',
    label: 'Continue Ep 7',
    sentence: 'Could not reach the source. Check your connection.',
    badge: 'Airing',
    episodeTitle: 'A letter from the north',
    episodeFacts: '12:04 of 23:40',
    number: '7',
    episode: 'Episode 7',
    left: '12 min left',
    score: '★ 8.1',
    showFacts: ['TV', '2026', '24 ep', '★ 8.1'],
    genres: ['Drama', 'Mystery'],
    onDisk: '4 episodes on disk',
    synopsis: 'A keeper counts the ships that never come back, and one night the light answers.',
    fresh: 'Ep 8 in 2 days',
  },
  worst: {
    title: 'The Extraordinarily Long Account of a Lighthouse Keeper Who Never Once Left 灯台守の長い長い物語 🌊',
    facts: 'Ep 1089.5, 999 min left, Donaudampfschifffahrtsgesellschaftskapitänsmützenhalter',
    short: 'Weiterschauen',
    label: 'Kontynuuj odtwarzanie od miejsca, w którym przerwano, odcinek 1089',
    sentence:
      'Could not reach the source. Check your connection, your proxy settings and whether another program is in the way, then try again. Donaudampfschifffahrtsgesellschaftskapitänsmützenhalter',
    badge: 'Ausstrahlung wird in Kürze fortgesetzt',
    episodeTitle: 'Supercalifragilisticexpialidocious_and_one_long_unbreakable_file_name_without_any_space_at_all',
    episodeFacts: '1:12:04 of 2:23:40',
    number: '1089.5',
    episode: 'Episode 1089.5 Supercalifragilisticexpialidocious_and_one_long_unbreakable_file_name',
    left: '999 min left until the end of this very long episode of a very long show',
    score: '★ 10.0',
    showFacts: ['Donaudampfschifffahrtsgesellschaft', '2026', '1,089 episodes', 'Not yet aired', '999 min', '★ 10.0'],
    genres: ['Psychological', 'Supernatural', 'Slice of Life', 'Mahou Shoujo', 'Mystery', 'Adventure', 'Sci-Fi'],
    onDisk: '1,089 episodes on disk, 27 specials and 14 films in several cuts',
    synopsis:
      'Donaudampfschifffahrtsgesellschaftskapitänsmützenhalter. A keeper counts the ships that never come back, and one night the light answers. '.repeat(
        12,
      ),
    fresh: 'Ep 1089.5 in 12 months, Donaudampfschifffahrtsgesellschaft',
  },
};
