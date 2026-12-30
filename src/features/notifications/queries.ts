// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { UNTIL_TOLD } from '../../app/lifetimes';

export const NOTIFICATIONS = ['notifications_list'] as const;

export const notificationsQuery = queryOptions({
  queryKey: NOTIFICATIONS,
  queryFn: () => commands.notifications_list(),
  staleTime: UNTIL_TOLD,
});
