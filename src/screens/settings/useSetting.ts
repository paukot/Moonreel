// SPDX-License-Identifier: GPL-3.0-or-later
// Writing the settings: a change applies at once, there is no Save (docs/02, Settings).
import { useMutation, useQueryClient, type QueryClient } from '@tanstack/react-query';
import type { Settings } from '../../api/bindings/Settings';
import { commands } from '../../api/commands';
import { backendsQuery, settingsQuery, useSettings } from '../../app/queries';
import { reason, useToastOnceGone } from '../../components/toastOnceGone';
import { toolsChanged } from '../../features/setup/queries';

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
  // What the pages of tools list.
  if (
    changed((key) =>
      /^(players\.\w+_path|players\.mpv_flatpak|downloads\.\w+_path|engine\.(use_)?curl_impersonate(_path)?)$/.test(
        key,
      ),
    )
  ) {
    toolsChanged(client);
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
