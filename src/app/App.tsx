// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { CommandError } from '../api/bindings/CommandError';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { errorText } from './errorText';
import { useLanguage } from './useLanguage';

function ErrorNote({ error }: { error: Pick<CommandError, 'code' | 'params'> }) {
  const { title, body, code } = errorText(error);
  return (
    <div role="alert" className="max-w-prose rounded-md bg-surface-2 p-4">
      <p className="text-heading">{title}</p>
      <p className="text-text-secondary">{body}</p>
      {code && <p className="text-caption text-text-muted">{code}</p>}
    </div>
  );
}

// A test page for the path from the database to the screen and back. The shell and its
// screens replace it.
export function App() {
  const { t } = useTranslation(['common', 'settings']);
  const client = useQueryClient();
  const bootstrap = useQuery({ queryKey: ['app_bootstrap'], queryFn: commands.app_bootstrap });
  useLanguage(bootstrap.data?.settings['ui.language']);
  const autoNext = useMutation({
    mutationFn: (on: boolean) => commands.settings_set('playback.auto_next', on),
    // Also after a failure, so that the box shows what the host holds.
    onSettled: () => client.invalidateQueries({ queryKey: ['app_bootstrap'] }),
  });
  const error = autoNext.error ?? bootstrap.error;

  return (
    <main className="flex flex-col items-start gap-4 p-6">
      <h1 className="text-title-lg">{t('app_name')}</h1>
      {bootstrap.data && (
        <>
          <p className="text-caption text-text-muted">{t('version', { version: bootstrap.data.version })}</p>
          <label className="flex h-9 items-center gap-2">
            <input
              type="checkbox"
              className="size-4 accent-accent"
              checked={bootstrap.data.settings['playback.auto_next']}
              disabled={autoNext.isPending}
              onChange={(event) => autoNext.mutate(event.target.checked)}
            />
            {t('settings:playback.auto_next')}
          </label>
          {bootstrap.data.storage_error && <ErrorNote error={bootstrap.data.storage_error} />}
        </>
      )}
      {error && <ErrorNote error={toIpcError(error)} />}
    </main>
  );
}
