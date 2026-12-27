// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions, type QueryClient } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import { backendsQuery, settingsQuery } from '../../app/queries';

/**
 * The tools, looked for anew each time a page that lists them opens (docs/11, Discovery).
 * What an event or a change of the page's own brings is read with `readToolsAgain`.
 */
export const setupStatusQuery = queryOptions({
  queryKey: ['setup_status'],
  queryFn: () => commands.setup_status(true),
  staleTime: Infinity,
  refetchOnMount: 'always',
});

/** What the host knows now, without looking again. */
export async function readToolsAgain(client: QueryClient): Promise<void> {
  const { queryKey } = setupStatusQuery;
  // An answer on its way may be older than what has happened.
  await client.cancelQueries({ queryKey });
  client.setQueryData(queryKey, await commands.setup_status());
}

/** After a tool has come, gone or changed: what else the host answers from it. */
export function toolsChanged(client: QueryClient): void {
  void client.invalidateQueries({ queryKey: backendsQuery.queryKey });
  void client.invalidateQueries({ queryKey: ['downloads_estimate'] });
  // A chosen file is a setting.
  void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
  readToolsAgain(client).catch((error: unknown) =>
    commands.app_log('warn', `tools not read again: ${String(error)}`).catch(() => undefined),
  );
}
