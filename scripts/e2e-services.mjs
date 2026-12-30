// SPDX-License-Identifier: GPL-3.0-or-later
// AniList and MyAnimeList as far as Moonreel asks them, for the flows of scripts/e2e-flows.mjs: a
// few made-up shows, and one account on each with a list that changes as the real one would. A
// flow reads and changes the lists as the user does on the web page of the service.
import http from 'node:http';

const show = (id, title, more) => ({
  id,
  idMal: id + 100,
  title,
  format: 'TV',
  status: 'FINISHED',
  episodes: 12,
  genres: ['Drama'],
  score: 75,
  about: `Nobody has heard of ${title} before.`,
  ...more,
});

export const SHOWS = {
  light: show(1, 'The Light in the Tower', { episodes: 3, genres: ['Drama', 'Fantasy'], score: 86 }),
  glass: show(2, 'Harbour of Glass', { episodes: 2, genres: ['Mystery'] }),
  film: show(3, 'Paper Moon Express', { episodes: 1, format: 'MOVIE', genres: ['Comedy'], score: 91 }),
  orchard: show(4, 'Winter Orchard', { genres: ['Fantasy'], score: 64 }),
  sequel: show(5, 'The Light in the Tower: Second Night', { episodes: 6 }),
  comet: show(6, 'Quiet Comet', { genres: ['Comedy'] }),
};
const ALL = Object.values(SHOWS);

const media = (one) => ({
  id: one.id,
  idMal: one.idMal,
  type: 'ANIME',
  title: { romaji: one.title, english: one.title, native: null },
  synonyms: [],
  format: one.format,
  status: one.status,
  episodes: one.episodes,
  duration: 24,
  season: 'SPRING',
  seasonYear: 2024,
  averageScore: one.score,
  genres: one.genres,
  coverImage: null,
  bannerImage: null,
  nextAiringEpisode: null,
  isAdult: false,
  description: one.about,
  trailer: null,
  studios: { edges: [{ isMain: true, node: { id: 40, name: 'Studio Lantern' } }] },
});

const person = (id, full) => ({ id, name: { full }, image: null });

/** What only the show page asks for. */
const detail = (one) => ({
  ...media(one),
  source: 'ORIGINAL',
  popularity: 1200,
  favourites: 34,
  tags: [{ name: 'Lighthouse', rank: 90, isMediaSpoiler: false, isGeneralSpoiler: false }],
  characters: {
    edges: [
      {
        role: 'MAIN',
        node: person(70, 'Nagi Tomoshibi'),
        voiceActors: [{ ...person(80, 'Made Up'), languageV2: 'Japanese' }],
      },
    ],
  },
  staff: { edges: [{ role: 'Director', node: person(81, 'Also Made Up') }] },
  recommendations: { nodes: [{ rating: 5, mediaRecommendation: media(SHOWS.orchard) }] },
  streamingEpisodes: [],
  relations: { edges: one === SHOWS.light ? [{ relationType: 'SEQUEL', node: media(SHOWS.sequel) }] : [] },
  rankings: [],
  stats: { scoreDistribution: [{ score: 80, amount: 12 }], statusDistribution: [{ status: 'CURRENT', amount: 7 }] },
  externalLinks: [],
  reviews: { nodes: [] },
});

const named = (text) => {
  const words = text.toLowerCase();
  return ALL.filter((one) => one.title.toLowerCase().includes(words) || words.includes(one.title.toLowerCase()));
};

/** One page of the shows that a set of filters leaves. */
function discover(variables) {
  const { search, genre_in: genres, format_in: formats, page, perPage, sort } = variables;
  const left = ALL.filter(
    (one) =>
      (!search || named(search).includes(one)) &&
      (!genres || genres.every((genre) => one.genres.includes(genre))) &&
      (!formats || formats.includes(one.format)),
  );
  if (sort?.[0] === 'SCORE_DESC') left.sort((one, other) => other.score - one.score);
  const end = page * perPage;
  return {
    pageInfo: { currentPage: page, hasNextPage: end < left.length, total: left.length },
    media: left.slice(end - perPage, end).map(media),
  };
}

/** The pages of a request for the catalog, each under its name. */
function pages(query, variables) {
  const answers = {};
  for (const [, alias, rest] of query.matchAll(/(\w+): Page\([^)]*\) \{([^:]*)/g)) {
    const text = variables[rest.match(/search: \$(\w+)/)?.[1] ?? alias.replace(/^q/, 't')] ?? variables.text;
    if (rest.includes('studios(search')) answers[alias] = { studios: [] };
    else if (rest.includes('staff(search')) answers[alias] = { staff: [] };
    else if (rest.includes('airingSchedules')) answers[alias] = { airingSchedules: [] };
    else if (/^q\d+$|^shows$/.test(alias)) answers[alias] = { media: named(text).map(media) };
    else if (/^(because|sequels)/.test(alias)) answers[alias] = { media: [] };
    else answers[alias] = { media: ALL.map(media) };
  }
  return answers;
}

/** An AniList account: its entries by the ID of the show. */
class AnilistList {
  entries = new Map();
  #ids = 500;

  /** What the user does on anilist.co. */
  put(one, fields) {
    const before = this.entries.get(one.id) ?? {
      id: (this.#ids += 1),
      mediaId: one.id,
      status: 'PLANNING',
      progress: 0,
      score: 0,
      repeat: 0,
      startedAt: { year: null, month: null, day: null },
      completedAt: { year: null, month: null, day: null },
      notes: null,
      private: false,
      hiddenFromStatusLists: false,
      priority: 0,
      customLists: null,
      advancedScores: null,
    };
    const entry = { ...before, ...fields, updatedAt: Math.floor(Date.now() / 1000), media: { idMal: one.idMal } };
    this.entries.set(one.id, entry);
    return entry;
  }
}

/** The same on MyAnimeList, by its own IDs. */
class MalList {
  entries = new Map();

  put(one, fields) {
    const before = this.entries.get(one.idMal) ?? {
      status: 'plan_to_watch',
      score: 0,
      num_episodes_watched: 0,
      is_rewatching: false,
      num_times_rewatched: 0,
      priority: 0,
      tags: [],
      comments: '',
    };
    const entry = { ...before, ...fields, updated_at: new Date().toISOString() };
    this.entries.set(one.idMal, entry);
    return entry;
  }
}

const VIEWER = {
  id: 9,
  name: 'LanternWatcher',
  siteUrl: 'https://anilist.co/user/LanternWatcher',
  avatar: { large: null },
  options: { titleLanguage: 'ENGLISH' },
  unreadNotificationCount: 0,
  mediaListOptions: { scoreFormat: 'POINT_100', animeList: { customLists: [] } },
};
const NONE = { pageInfo: { hasNextPage: false }, nodes: [] };

const byId = (id) => ALL.find((one) => one.id === id);

/** What the data of a GraphQL answer holds. Null for what AniList does not have. */
function anilist(list, query, variables) {
  if (query.includes('SaveMediaListEntry')) {
    const { mediaId, scoreRaw, ...fields } = variables;
    const sent = scoreRaw === undefined ? fields : { ...fields, score: scoreRaw };
    // AniList names every custom list with whether the entry is in it.
    delete sent.customLists;
    return { SaveMediaListEntry: list.put(byId(mediaId), sent) };
  }
  if (query.includes('DeleteMediaListEntry')) {
    const entry = [...list.entries.values()].find((one) => one.id === variables.id);
    if (!entry) return null;
    list.entries.delete(entry.mediaId);
    return { DeleteMediaListEntry: { deleted: true } };
  }
  if (query.includes('MediaListCollection')) {
    return { Viewer: VIEWER, MediaListCollection: { lists: [{ entries: [...list.entries.values()] }] } };
  }
  if (query.includes('sort: UPDATED_TIME_DESC') && query.includes('userId: $userId, type: ANIME')) {
    const newest = [...list.entries.values()].toSorted((one, other) => other.updatedAt - one.updatedAt);
    return { Viewer: VIEWER, Page: { pageInfo: { hasNextPage: false }, mediaList: newest } };
  }
  if (query.includes('MediaList(userId')) {
    const entry = list.entries.get(variables.mediaId);
    return entry ? { MediaList: entry } : null;
  }
  if (query.includes('isFollowing: true')) {
    return { Media: { recommendations: { nodes: [] } }, Page: { mediaList: [], pageInfo: { hasNextPage: false } } };
  }
  if (query.includes('favourites {')) {
    return { Viewer: { favourites: { anime: NONE, characters: NONE, staff: NONE, studios: NONE } } };
  }
  if (query.includes('Viewer')) return { Viewer: VIEWER };
  if (query.includes('MediaTagCollection')) {
    return { GenreCollection: ['Comedy', 'Drama', 'Fantasy', 'Mystery'], MediaTagCollection: [] };
  }
  if (query.includes('GenreCollection')) return { GenreCollection: ['Drama'] };
  if (query.includes('Media(id: $id')) {
    const one = byId(variables.id);
    return one ? { Media: detail(one) } : null;
  }
  if (query.includes('media(id_in: $ids')) {
    return { Page: { media: ALL.filter((one) => variables.ids.includes(one.id)).map(media) } };
  }
  if (query.includes('media(idMal_in: $ids')) {
    return { Page: { media: ALL.filter((one) => variables.ids.includes(one.idMal)).map(media) } };
  }
  if (query.includes('airingAt_greater: $from')) {
    return { Page: { pageInfo: { hasNextPage: false }, airingSchedules: [] } };
  }
  if (query.includes('perPage: $perPage')) return { Page: discover(variables) };
  return pages(query, variables);
}

/** Status and answer of a request to MyAnimeList, whose address is `path` under its version. */
function mal(list, method, path, form) {
  const id = Number(path.match(/^\/anime\/(\d+)/)?.[1]);
  const one = ALL.find(({ idMal }) => idMal === id);
  if (path.startsWith('/users/@me/animelist')) {
    const newest = [...list.entries].toSorted(([, one], [, other]) => other.updated_at.localeCompare(one.updated_at));
    return [200, { data: newest.map(([id, status]) => ({ node: { id }, list_status: status })), paging: {} }];
  }
  if (path.startsWith('/users/@me')) return [200, { id: 77, name: 'KeeperOfLists' }];
  if (path.startsWith('/anime/suggestions')) return [200, { data: [] }];
  if (!one) return [404, { error: 'not_found' }];
  if (path.includes('/my_list_status')) {
    if (method === 'DELETE') return [list.entries.delete(id) ? 200 : 404, {}];
    const { num_watched_episodes: watched, is_rewatching: again, tags, ...rest } = Object.fromEntries(form);
    const fields = Object.fromEntries(
      Object.entries(rest).map(([key, value]) => [key, /^\d+$/.test(value) ? Number(value) : value]),
    );
    if (tags !== undefined) fields.tags = tags.split(',').filter(Boolean);
    return [200, list.put(one, { ...fields, num_episodes_watched: Number(watched), is_rewatching: again === 'true' })];
  }
  if (path.includes('my_list_status')) return [200, { id, my_list_status: list.entries.get(id) }];
  return [200, { id, mean: 7.5, rank: 40, popularity: 900, num_list_users: 1000, num_scoring_users: 400 }];
}

/** Serves both, and AniSkip. */
export async function serveServices() {
  const lists = { anilist: new AnilistList(), mal: new MalList() };
  const server = http.createServer(async (request, response) => {
    let body = '';
    for await (const part of request) body += part;
    const answer = (status, value) => {
      response.writeHead(status, { 'content-type': 'application/json' });
      response.end(JSON.stringify(value));
    };
    if (request.url.startsWith('/mal/')) {
      if (request.url === '/mal/token') {
        const isCode = new URLSearchParams(body).get('code') === 'made-up-code';
        if (!isCode) return answer(400, { error: 'invalid_grant' });
        return answer(200, { access_token: 'made-up', refresh_token: 'made-up', expires_in: 2_592_000 });
      }
      const path = request.url.slice('/mal/v2'.length);
      return answer(...mal(lists.mal, request.method, path, new URLSearchParams(body)));
    }
    if (request.url === '/graphql') {
      const { query, variables } = JSON.parse(body);
      const data = anilist(lists.anilist, query, variables ?? {});
      return data
        ? answer(200, { data })
        : answer(404, { data: null, errors: [{ message: 'Not Found.', status: 404 }] });
    }
    // AniSkip, which knows none of these episodes.
    return answer(404, { found: false, results: [], message: 'No skip times found', statusCode: 404 });
  });
  // Node would close an idle connection after 5 s, now and then just as the app uses it again.
  server.keepAliveTimeout = 0;
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return { address: `127.0.0.1:${server.address().port}`, lists };
}
