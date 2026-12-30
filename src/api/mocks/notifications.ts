// SPDX-License-Identifier: GPL-3.0-or-later
// What the bell lists, for `npm run dev:mock`: one of each kind, the older ones read.
import { emit } from '@tauri-apps/api/event';
import type { Notice } from '../bindings/Notice';
import type { NotificationItem } from '../bindings/NotificationItem';
import { homeShowFixture } from './catalog';

const HOUR_S = 60 * 60;

export function notificationsFixture(): NotificationItem[] {
  const now = Math.floor(Date.now() / 1000);
  const said: [Notice, number | null, number][] = [
    [{ kind: 'aired', episode: 8 }, 31, 1],
    [{ kind: 'new_files', count: 2 }, 2, 3],
    [{ kind: 'sync_conflict', tracker: 'anilist' }, 32, 5],
    [{ kind: 'sign_in_ended', tracker: 'mal' }, null, 26],
    [{ kind: 'sign_in_ends', tracker: 'anilist', at: now + 14 * 24 * HOUR_S }, null, 30],
    [{ kind: 'new_files', count: 14 }, null, 50],
    [{ kind: 'app_update', version: '1.4.0' }, null, 75],
  ];
  return said.map(([notice, show, hours], at) => ({
    id: said.length - at,
    notice,
    show: show === null ? null : homeShowFixture(show),
    created_at: now - hours * HOUR_S,
    read: at > 2,
  }));
}

/** More than there is room for under the bell, the newest first. */
export const manyNoticesFixture = (length: number): NotificationItem[] =>
  Array.from({ length }, (_, at) => ({
    id: length - at,
    notice: { kind: 'aired', episode: length - at },
    show: homeShowFixture(31),
    created_at: Math.floor(Date.now() / 1000) - at * HOUR_S,
    read: at > 2,
  }));

export function notificationsMock() {
  let list = notificationsFixture();
  const unread = () => list.filter((one) => !one.read).length;
  return {
    unread,
    commands: {
      notifications_list: () => list,
      notifications_mark_read: ({ id }: Record<string, unknown>) => {
        list = list.map((one) => (id === undefined || one.id === id ? { ...one, read: true } : one));
        void emit('moonreel://notifications/changed', { unread: unread() });
        return null;
      },
    },
  };
}
