// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import type { ActivityKind } from '../bindings/ActivityKind';
import type { ActivityLikes } from '../bindings/ActivityLikes';
import type { ActivityPage } from '../bindings/ActivityPage';
import type { AnilistActivity } from '../bindings/AnilistActivity';
import type { AnilistNotice } from '../bindings/AnilistNotice';
import type { AnilistProfile } from '../bindings/AnilistProfile';
import type { Favourite } from '../bindings/Favourite';
import type { FavouriteKind } from '../bindings/FavouriteKind';
import type { FollowingPage } from '../bindings/FollowingPage';
import type { HomeShow } from '../bindings/HomeShow';
import type { ListComparison } from '../bindings/ListComparison';
import type { LoginStart } from '../bindings/LoginStart';
import type { MalNumbers } from '../bindings/MalNumbers';
import type { MalProfile } from '../bindings/MalProfile';
import type { ProfilePart } from '../bindings/ProfilePart';
import type { ShowOnAnilist } from '../bindings/ShowOnAnilist';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { SyncStep } from '../bindings/SyncStep';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerClient } from '../bindings/TrackerClient';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { TrackerQueue } from '../bindings/TrackerQueue';
import type { Vote } from '../bindings/Vote';
import { homeShowFixture } from './catalog';

const unixNow = () => Math.floor(Date.now() / 1000);

/** An account that has just signed in: its first sync is still to come. */
export const accountFixture = (tracker: TrackerKind): TrackerAccount => ({
  tracker,
  username: tracker === 'anilist' ? 'LanternWatcher' : 'HarbourViewer',
  user_id: tracker === 'anilist' ? '1001' : '2002',
  client_id: null,
  status: 'connected',
  last_synced_at: null,
  score_format: tracker === 'anilist' ? 'ten_decimal' : 'ten',
  signed_in_until: null,
  created_at: unixNow(),
  avatar_url: tracker === 'anilist' ? 'https://s4.anilist.co/file/avatar/large/1001.png' : null,
  title_language: tracker === 'anilist' ? 'english' : null,
  unread: tracker === 'anilist' ? 3 : 0,
});

export const queueFixture = (tracker: TrackerKind): TrackerQueue => ({
  tracker,
  running: false,
  error: null,
  waiting: 0,
  failed: [],
});

export const comparisonFixture: ListComparison = {
  only_here: 14,
  only_there: 212,
  equal: 86,
  different: 9,
  unmatched: 0,
};

const part = (name: string, shows: number, id: number | null = null, mean_score = 74): ProfilePart => ({
  name,
  id,
  shows,
  minutes: shows * 290,
  mean_score,
});

export const malProfileFixture = (): MalProfile => ({
  name: 'HarbourViewer',
  shows: 187,
  episodes: 2214,
  days: 37.4,
  mean_score: 7.42,
  watching: 6,
  completed: 141,
  on_hold: 5,
  dropped: 9,
  planned: 26,
});

export const malNumbersFixture: MalNumbers = {
  mal_id: 90001,
  mean: 8.31,
  rank: 214,
  popularity: 87,
  listed: 1_204_311,
  scored: 640_128,
};

export const profileFixture = (): AnilistProfile => ({
  name: 'LanternWatcher',
  page: 'https://anilist.co/user/LanternWatcher',
  avatar_url: 'https://s4.anilist.co/file/avatar/large/1001.png',
  banner_url: 'https://s4.anilist.co/file/banner/1001.jpg',
  since: unixNow() - 6 * 365 * 24 * 3600,
  shows: 212,
  episodes: 2840,
  minutes: 66_400,
  mean_score: 73.4,
  formats: [part('TV', 160), part('MOVIE', 34, null, 81), part('OVA', 18)],
  statuses: [part('COMPLETED', 170), part('CURRENT', 9), part('PLANNING', 33)],
  scores: [part('60', 20), part('70', 61), part('80', 48), part('90', 12)],
  lengths: [part('1', 34), part('2-6', 12), part('7-16', 120), part('17-28', 40), part('101+', 6)],
  years: [part('2025', 31), part('2024', 44), part('2019', 28)],
  genres: [part('Drama', 120), part('Mystery', 74), part('Fantasy', 60)],
  tags: [part('Coming of Age', 41), part('Ensemble Cast', 38)],
  studios: [part('Studio Breakwater', 14, 44), part('Tidewater Pictures', 9, 45)],
  voices: [part('Hana Mori', 22, 12)],
  staff: [part('Ren Aoki', 8, 13)],
});

export const favouritesFixture: Favourite[] = [
  { kind: 'show', id: 1, name: 'The Lantern Keeper', image_url: null },
  { kind: 'show', id: 34, name: 'Paper Boats', image_url: null },
  { kind: 'character', id: 11, name: 'The Keeper', image_url: null },
  { kind: 'staff', id: 12, name: 'Hana Mori', image_url: null },
  { kind: 'studio', id: 44, name: 'Studio Breakwater', image_url: null },
];

export const onAnilistFixture: ShowOnAnilist = {
  following: [
    {
      name: 'TideReader',
      page: 'https://anilist.co/user/TideReader',
      avatar_url: 'https://s4.anilist.co/file/avatar/large/1002.png',
      status: 'watching',
      progress: 4,
      score: null,
    },
    {
      name: 'Saltmarsh',
      page: 'https://anilist.co/user/Saltmarsh',
      avatar_url: null,
      status: 'completed',
      progress: 12,
      score: 85,
    },
  ],
  votes: [],
};

const named = (anilist_id: number) => ({
  anilist_id,
  title_romaji: null,
  title_english: homeShowFixture(anilist_id).title,
  title_native: null,
});

const PEOPLE = ['TideReader', 'Saltmarsh', 'LanternWatcher', 'Bartholomew-Fitzgerald-Northwind', 'Jo'];
const personFixture = (name: string) => ({ name, page: `https://anilist.co/user/${name}`, avatar_url: null });

const DEEDS: ActivityKind[] = [
  { kind: 'watched', episodes: '7' },
  { kind: 'completed' },
  { kind: 'planned' },
  { kind: 'watched', episodes: '1 - 12' },
  { kind: 'dropped' },
  { kind: 'rewatched', episodes: '3' },
  { kind: 'paused' },
  { kind: 'completed_again' },
];

/** One of the many that the feed has, the newest first. */
const activityFixture = (at: number): AnilistActivity => ({
  id: 9000 - at,
  by: personFixture(PEOPLE[at % PEOPLE.length]!),
  did: DEEDS[at % DEEDS.length]!,
  show: named([1, 2, 34, 36, 5][at % 5]!),
  at: unixNow() - at * at * 900 - 120,
  page: `https://anilist.co/activity/${9000 - at}`,
  replies: at % 3,
  likes: { count: at % 4, own: at % 4 === 3 },
});

const ACTIVITIES = 60;
const PER_PAGE = 25;

export const noticesFixture = (): AnilistNotice[] => {
  const ago = (hours: number) => unixNow() - hours * 3600;
  return [
    { id: 5, created_at: ago(1), what: { kind: 'aired', show: named(2), episode: 5 } },
    {
      id: 4,
      created_at: ago(5),
      what: { kind: 'followed', user: 'TideReader', page: 'https://anilist.co/user/TideReader' },
    },
    { id: 3, created_at: ago(30), what: { kind: 'related', show: named(3) } },
    {
      id: 2,
      created_at: ago(50),
      what: { kind: 'liked', user: 'Saltmarsh', page: 'https://anilist.co/activity/2' },
    },
    { id: 1, created_at: ago(90), what: { kind: 'changed', show: named(4), reason: null } },
  ];
};

export interface TrackersScene {
  /** Whether Moonreel is registered with the trackers itself. */
  builtIn?: boolean;
  comparison?: ListComparison;
  accounts?: TrackerAccount[];
  queues?: TrackerQueue[];
  conflicts?: SyncConflictRow[];
  /** The shows without an entry on a tracker. */
  missing?: Partial<Record<TrackerKind, HomeShow[]>>;
  profile?: AnilistProfile;
  favourites?: Favourite[];
  onAnilist?: ShowOnAnilist;
  notices?: AnilistNotice[];
  activities?: AnilistActivity[];
  following?: string[];
  malProfile?: MalProfile;
  malNumbers?: MalNumbers | null;
}

const tell = (tracker: TrackerKind, step: SyncStep) => void emit('moonreel://trackers/sync', { tracker, step });

export function trackersMock(scene: TrackersScene = {}) {
  const { builtIn = true, comparison = comparisonFixture, missing = {} } = scene;
  const { profile = profileFixture(), notices = noticesFixture() } = scene;
  const { malProfile = malProfileFixture(), malNumbers = malNumbersFixture } = scene;
  let {
    accounts = [],
    queues = [],
    conflicts = [],
    favourites = favouritesFixture,
    onAnilist = onAnilistFixture,
    activities = Array.from({ length: ACTIVITIES }, (_, at) => activityFixture(at)),
  } = scene;
  const { following = PEOPLE.filter((name) => name !== 'LanternWatcher') } = scene;

  return {
    trackers_status: (): TrackerAccount[] => accounts,
    trackers_queue: (): TrackerQueue[] =>
      accounts.map(({ tracker }) => queues.find((one) => one.tracker === tracker) ?? queueFixture(tracker)),
    trackers_clients: (): TrackerClient[] => [
      { tracker: 'anilist', built_in: builtIn, redirects: ['moonreel://auth/anilist'] },
      { tracker: 'mal', built_in: builtIn, redirects: ['http://127.0.0.1:24873/callback', 'moonreel://auth/mal'] },
    ],
    trackers_begin_login: ({ tracker }: Record<string, unknown>): LoginStart =>
      tracker === 'anilist'
        ? {
            tracker: 'anilist',
            authorize_url: 'https://anilist.co/api/v2/oauth/authorize?client_id=1&response_type=token&state=mock',
            paste_url: 'https://anilist.co/api/v2/oauth/authorize?client_id=2&response_type=token',
          }
        : {
            tracker: 'mal',
            authorize_url: 'https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id=1&state=mock',
            paste_url: null,
          },
    trackers_finish_login: ({ tracker }: Record<string, unknown>): TrackerAccount => {
      const created = accountFixture(tracker as TrackerKind);
      accounts = [...accounts.filter((a) => a.tracker !== created.tracker), created];
      return created;
    },
    trackers_compare: (): ListComparison => comparison,
    trackers_missing: ({ tracker }: Record<string, unknown>): HomeShow[] => missing[tracker as TrackerKind] ?? [],
    trackers_disconnect: ({ tracker }: Record<string, unknown>) => {
      const kind = tracker as TrackerKind;
      accounts = accounts.filter((a) => a.tracker !== kind);
      queues = queues.filter((one) => one.tracker !== kind);
      conflicts = conflicts.filter((c) => c.tracker !== kind);
      return null;
    },
    trackers_sync_now: ({ tracker }: Record<string, unknown>): SyncReport => {
      const kind = tracker as TrackerKind;
      accounts = accounts.map((a) => (a.tracker === kind ? { ...a, last_synced_at: unixNow() } : a));
      queues = queues.filter((one) => one.tracker !== kind);
      const report = { tracker: kind, pulled: 2, pushed: 1, merged: 0, conflicts: 0, unmatched: 0 };
      tell(kind, { kind: 'started' });
      tell(kind, { kind: 'finished', report, error: null });
      return report;
    },
    trackers_retry: ({ tracker }: Record<string, unknown>) => {
      const kind = tracker as TrackerKind;
      queues = queues.filter((one) => one.tracker !== kind);
      tell(kind, { kind: 'queue' });
      return null;
    },
    trackers_conflicts_list: (): SyncConflictRow[] => conflicts,
    trackers_conflict_resolve: ({ conflictId }: Record<string, unknown>) => {
      conflicts = conflicts.filter((c) => c.id !== Number(conflictId));
      return null;
    },
    trackers_profile: (): AnilistProfile => profile,
    trackers_favourites: (): Favourite[] => (accounts.some((a) => a.tracker === 'anilist') ? favourites : []),
    trackers_set_favourite: ({ kind, id, on }: Record<string, unknown>) => {
      const one = { kind: kind as FavouriteKind, id: Number(id) };
      favourites = favourites.filter((other) => other.kind !== one.kind || other.id !== one.id);
      if (on) favourites = [...favourites, { ...one, name: `${one.kind} ${one.id}`, image_url: null }];
      return null;
    },
    trackers_show: (): ShowOnAnilist => onAnilist,
    trackers_recommend: ({ recommended, vote }: Record<string, unknown>) => {
      const anilist_id = Number(recommended);
      const others = onAnilist.votes.filter((one) => one.anilist_id !== anilist_id);
      onAnilist = { ...onAnilist, votes: [...others, { anilist_id, vote: vote as Vote }] };
      return null;
    },
    trackers_activity: ({ page }: Record<string, unknown>): ActivityPage => {
      const end = Number(page) * PER_PAGE;
      return { activities: activities.slice(end - PER_PAGE, end), has_next_page: end < activities.length };
    },
    trackers_like: ({ id, on }: Record<string, unknown>): ActivityLikes => {
      const own = on === true;
      const { likes } = activities.find((one) => one.id === id)!;
      const liked = { own, count: likes.count + Number(own) - Number(likes.own) };
      activities = activities.map((one) => (one.id === id ? { ...one, likes: liked } : one));
      return liked;
    },
    trackers_following: (): FollowingPage => ({ people: following.map(personFixture), has_next_page: false }),
    trackers_mal_profile: (): MalProfile => malProfile,
    trackers_mal_show: (): MalNumbers | null => malNumbers,
    trackers_notifications: (): AnilistNotice[] => {
      accounts = accounts.map((a) => ({ ...a, unread: 0 }));
      return notices;
    },
  };
}
