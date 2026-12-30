// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { UNTIL_TOLD } from '../../app/lifetimes';
import { toastError } from '../../app/toastError';

export const NOTIFICATIONS = ['notifications_list'] as const;

export const notificationsQuery = queryOptions({
  queryKey: NOTIFICATIONS,
  queryFn: () => commands.notifications_list(),
  staleTime: UNTIL_TOLD,
});

/** Where all of them are. */
export const NOTICES_PATH = '/notifications';

export const ANILIST_NOTICES = 'https://anilist.co/notifications';

/** Marks one as read, or all of them. The host tells of it. */
export const markRead = (id?: number) => void commands.notifications_mark_read(id).catch(toastError);
