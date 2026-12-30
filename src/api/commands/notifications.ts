// SPDX-License-Identifier: GPL-3.0-or-later
import type { NotificationItem } from '../bindings/NotificationItem';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const notificationsCommands = {
  /** The newest first. */
  notifications_list: () => invoke<NotificationItem[]>('notifications_list'),
  /** One, or without an ID all of them. */
  notifications_mark_read: (id?: number) => invoke<null>('notifications_mark_read', { id }),
} satisfies Partial<Record<CommandName, unknown>>;
