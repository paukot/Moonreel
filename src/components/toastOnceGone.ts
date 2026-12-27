// SPDX-License-Identifier: GPL-3.0-or-later
// How a failed write or command is said.
import { useEffect, useRef } from 'react';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { showToast } from './ui/toasts';

/**
 * What a failed write is said with. `refusal` is the row's own words for a value the host does
 * not take, which say nothing of a disk that is full.
 */
export function reason(error: unknown, refusal?: string): string {
  const failure = toIpcError(error);
  return (failure.code === 'app.setting_invalid' && refusal) || errorText(failure).body;
}

/**
 * For the options of a write, which are heard also once its row is gone, as after a change of
 * page: a toast says why, where the row no longer can. The host can also answer between the press
 * that leaves a field and the click that takes the page away, so what a row has shown counts as
 * read only once a key or a pointer was pressed with it on screen.
 */
export function useToastOnceGone(refusal?: string): (error: unknown) => void {
  const gone = useRef(false);
  const unread = useRef<(toast: boolean) => void>(undefined);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      unread.current?.(true);
    };
  }, []);
  return (error) => {
    const tell = () => {
      const { title } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: reason(error, refusal) });
    };
    if (gone.current) return tell();
    unread.current?.(false);
    const events = new AbortController();
    const settle = (toast: boolean) => {
      unread.current = undefined;
      events.abort();
      if (toast) tell();
    };
    unread.current = settle;
    for (const type of ['pointerdown', 'keydown']) {
      window.addEventListener(type, () => settle(false), { capture: true, signal: events.signal });
    }
  };
}
