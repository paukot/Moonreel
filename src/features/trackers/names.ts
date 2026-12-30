// SPDX-License-Identifier: GPL-3.0-or-later
import type { CommandError } from '../../api/bindings/CommandError';
import { errorText } from '../../app/errorText';

/** The keys of the names of the services, in the words of the bar, which are always there. */
export const TRACKER_NAMES = { anilist: 'nav:notifications.anilist', mal: 'nav:notifications.mal' } as const;

/** What the words of a tracker's error leave open is whose it is. */
export const trackerErrorText = ({ code, params }: Pick<CommandError, 'code' | 'params'>, tracker: string) =>
  errorText({ code, params: { ...params, tracker } });
