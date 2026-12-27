// SPDX-License-Identifier: GPL-3.0-or-later
// Writing the settings: a change applies at once, there is no Save (docs/02, Settings).
import { useMutation, useQueryClient, type QueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import type { Settings } from '../../api/bindings/Settings';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { backendsQuery, settingsQuery, useSettings } from '../../app/queries';
import { showToast } from '../../components/ui/toasts';

/** One write after another, also across pages, so that each arrives in the order it was made. */
export const WRITES = { id: 'settings' };

/** What the host fills with a title, which follows a setting. */
const TITLED = [
  'catalog_home',
  'catalog_show',
  'catalog_search_metadata',
  'library_list',
  'history_list',
  'downloads_files',
];

/**
 * Reads the settings again, and what else is read from the host and depends on one of `keys`.
 * Waited for the settings only: the rest may take a while.
 */
export function readAgain(client: QueryClient, keys: readonly string[]): Promise<void> {
  const changed = (test: (key: string) => boolean) => keys.some(test);
  if (changed((key) => key.startsWith('players.') || key === 'playback.default_backend')) {
    void client.invalidateQueries({ queryKey: backendsQuery.queryKey });
  }
  if (changed((key) => key === 'library.continue_days')) {
    void client.invalidateQueries({ queryKey: ['catalog_home', 'local'] });
  }
  if (changed((key) => key === 'ui.title_language')) {
    for (const name of TITLED) void client.invalidateQueries({ queryKey: [name] });
  }
  return client.invalidateQueries({ queryKey: settingsQuery.queryKey });
}

/** The settings, on a page: the frame draws one only once they are there. */
export const usePageSettings = () => useSettings().data as Settings;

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

/** `refusal` says why the host does not take a value, where its own words say too little. */
export function useSetting<K extends keyof Settings>(key: K, refusal?: string) {
  const client = useQueryClient();
  const tellOnceGone = useToastOnceGone(refusal);
  const stored = usePageSettings()[key];
  const write = useMutation({
    mutationKey: ['settings_set', key],
    scope: WRITES,
    mutationFn: (value: Settings[K]) => commands.settings_set(key, value),
    onError: tellOnceGone,
    // Also after a refusal, where the control goes back to what is stored. Waited for, so that
    // the old value is not shown in between.
    onSettled: () => readAgain(client, [key]),
  });
  return {
    value: write.isPending ? write.variables : stored,
    write: write.mutate,
    error: write.isError ? reason(write.error, refusal) : undefined,
    forget: write.reset,
  };
}
