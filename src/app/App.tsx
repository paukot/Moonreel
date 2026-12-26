// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { commands } from '../api/commands';

// A test page for the path from the database to the screen and back. The design system and
// the translations replace it, so its text is not in src/locales/.
export function App() {
  const client = useQueryClient();
  const bootstrap = useQuery({ queryKey: ['app_bootstrap'], queryFn: commands.app_bootstrap });
  const autoNext = useMutation({
    mutationFn: (on: boolean) => commands.settings_set('playback.auto_next', on),
    // Also after a failure, so that the box shows what the host holds.
    onSettled: () => client.invalidateQueries({ queryKey: ['app_bootstrap'] }),
  });
  const error = autoNext.error ?? bootstrap.error;

  return (
    <main>
      <h1>Moonreel</h1>
      {bootstrap.data && (
        <>
          <p>{`Version ${bootstrap.data.version}`}</p>
          <label>
            <input
              type="checkbox"
              checked={bootstrap.data.settings['playback.auto_next']}
              disabled={autoNext.isPending}
              onChange={(event) => autoNext.mutate(event.target.checked)}
            />
            Play the next episode automatically
          </label>
          {bootstrap.data.storage_error && <p role="alert">{bootstrap.data.storage_error.code}</p>}
        </>
      )}
      {error && <p role="alert">{error.message}</p>}
    </main>
  );
}
