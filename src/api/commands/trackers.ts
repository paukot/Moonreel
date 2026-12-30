// SPDX-License-Identifier: GPL-3.0-or-later
import type { ActivityLikes } from '../bindings/ActivityLikes';
import type { ActivityPage } from '../bindings/ActivityPage';
import type { AnilistNotice } from '../bindings/AnilistNotice';
import type { AnilistProfile } from '../bindings/AnilistProfile';
import type { ConflictChoice } from '../bindings/ConflictChoice';
import type { Favourite } from '../bindings/Favourite';
import type { FavouriteKind } from '../bindings/FavouriteKind';
import type { FollowingPage } from '../bindings/FollowingPage';
import type { HomeShow } from '../bindings/HomeShow';
import type { ListComparison } from '../bindings/ListComparison';
import type { LoginStart } from '../bindings/LoginStart';
import type { MalNumbers } from '../bindings/MalNumbers';
import type { MalProfile } from '../bindings/MalProfile';
import type { ShowOnAnilist } from '../bindings/ShowOnAnilist';
import type { SyncConflictRow } from '../bindings/SyncConflictRow';
import type { SyncReport } from '../bindings/SyncReport';
import type { TrackerAccount } from '../bindings/TrackerAccount';
import type { TrackerClient } from '../bindings/TrackerClient';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { TrackerQueue } from '../bindings/TrackerQueue';
import type { Vote } from '../bindings/Vote';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const trackersCommands = {
  trackers_status: () => invoke<TrackerAccount[]>('trackers_status'),
  trackers_queue: () => invoke<TrackerQueue[]>('trackers_queue'),
  trackers_clients: () => invoke<TrackerClient[]>('trackers_clients'),
  trackers_begin_login: (tracker: TrackerKind) => invoke<LoginStart>('trackers_begin_login', { tracker }),
  trackers_finish_login: (tracker: TrackerKind, pasted: string) =>
    invoke<TrackerAccount>('trackers_finish_login', { tracker, pasted }),
  trackers_compare: (tracker: TrackerKind) => invoke<ListComparison>('trackers_compare', { tracker }),
  /** The shows of the lists that have no entry on this tracker. */
  trackers_missing: (tracker: TrackerKind) => invoke<HomeShow[]>('trackers_missing', { tracker }),
  trackers_disconnect: (tracker: TrackerKind) => invoke<null>('trackers_disconnect', { tracker }),
  trackers_sync_now: (tracker: TrackerKind) => invoke<SyncReport>('trackers_sync_now', { tracker }),
  trackers_retry: (tracker: TrackerKind) => invoke<null>('trackers_retry', { tracker }),
  trackers_conflicts_list: () => invoke<SyncConflictRow[]>('trackers_conflicts_list'),
  trackers_conflict_resolve: (conflictId: number, choice: ConflictChoice) =>
    invoke<null>('trackers_conflict_resolve', { conflictId, choice }),
  trackers_profile: () => invoke<AnilistProfile>('trackers_profile'),
  /** As they were read last: nothing is asked of AniList. */
  trackers_favourites: () => invoke<Favourite[]>('trackers_favourites'),
  trackers_set_favourite: (kind: FavouriteKind, id: number, on: boolean) =>
    invoke<null>('trackers_set_favourite', { kind, id, on }),
  trackers_show: (anilistId: number) => invoke<ShowOnAnilist>('trackers_show', { anilistId }),
  trackers_recommend: (anilistId: number, recommended: number, vote: Vote) =>
    invoke<null>('trackers_recommend', { anilistId, recommended, vote }),
  /** What the user and those they follow at AniList did with their lists. */
  trackers_activity: (page: number) => invoke<ActivityPage>('trackers_activity', { page }),
  trackers_like: (id: number, on: boolean) => invoke<ActivityLikes>('trackers_like', { id, on }),
  trackers_following: (page: number) => invoke<FollowingPage>('trackers_following', { page }),
  trackers_mal_profile: () => invoke<MalProfile>('trackers_mal_profile'),
  /** Nothing for a show that MyAnimeList does not have. */
  trackers_mal_show: (anilistId: number) => invoke<MalNumbers | null>('trackers_mal_show', { anilistId }),
  /** AniList takes them for read by this. */
  trackers_notifications: () => invoke<AnilistNotice[]>('trackers_notifications'),
} satisfies Partial<Record<CommandName, unknown>>;
