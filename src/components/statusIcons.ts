// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, Check, CircleX, Eye, Pause } from 'lucide-react';
import type { LibraryStatus } from '../api/bindings/LibraryStatus';

/** The mark of each list of the user's. Its word is always said with it. */
export const STATUS_ICONS = {
  watching: Eye,
  planning: Bookmark,
  completed: Check,
  paused: Pause,
  dropped: CircleX,
} as const satisfies Record<LibraryStatus, unknown>;
