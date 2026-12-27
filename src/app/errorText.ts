// SPDX-License-Identifier: GPL-3.0-or-later
// The words for a code of the host (docs/10-errors-and-recovery.md, Principles).
import i18next from 'i18next';
import type { CommandError } from '../api/bindings/CommandError';
import { namedPlayers } from '../features/player/names';

export interface ErrorText {
  title: string;
  body: string;
  /** Set when the code has no text of its own, to be shown in small print. */
  code?: string;
}

export function errorText({ code, params }: Pick<CommandError, 'code' | 'params'>): ErrorText {
  const has = (key: string) => i18next.exists(`errors:${key}.title`);
  const generic = `${code.split('.')[0]}.generic`;
  const key = has(code) ? code : has(generic) ? generic : 'app.generic';
  // The code is known only at run time, so the key cannot be checked against the files.
  const text = (part: 'title' | 'body') =>
    i18next.t(`errors:${key}.${part}` as 'errors:app.generic.title', {
      ...namedPlayers(params ?? {}),
      // Some have a text of their own for a reason, such as `body_disk_full`.
      context: typeof params?.reason === 'string' ? params.reason : undefined,
    });
  return { title: text('title'), body: text('body'), ...(key === code ? {} : { code }) };
}

/** The words of a toast: a notice of its own, or those of an error (docs/14, Toast texts). */
export function noticeText(notice: Pick<CommandError, 'code' | 'params'>): ErrorText {
  const key = `notices:toast.${notice.code}`;
  if (!i18next.exists(`${key}.title`)) return errorText(notice);
  const text = (part: 'title' | 'body') =>
    i18next.t(`${key}.${part}` as 'notices:toast.player.progress_not_saved.title', namedPlayers(notice.params ?? {}));
  return { title: text('title'), body: text('body') };
}
