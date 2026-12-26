// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { Banner } from '../components/ui/Banner';
import { Button } from '../components/ui/Button';
import { useHeldFocus } from '../components/useHeldFocus';
import { offline, useConnectionStore } from './connection';
import { errorText } from './errorText';
import { useBootstrap } from './queries';

// The queries whose command runs the engine, and so asks the source.
const ASKS_SOURCE = ['engine_search', 'engine_episodes'];

/**
 * At most one banner. docs/02 (App shell) ranks them, and data that cannot be used comes
 * first: a newer Moonreel wrote it, or it cannot be read at all. Being offline comes last.
 */
export function BannerSlot() {
  // Redraws the text when the language changes.
  useTranslation('errors');
  const bootstrap = useBootstrap();
  const error = bootstrap.data?.storage_error ?? (bootstrap.error && toIpcError(bootstrap.error));
  if (!error) return <Offline />;

  const { body, code } = errorText(error);
  return (
    <Banner level="blocking">
      {body} {code && <span className="text-caption text-text-muted">{code}</span>}
    </Banner>
  );
}

function Offline() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const shown = useConnectionStore((state) => offline(state) && !state.dismissed);
  // All on screen may be answered from this computer, so AniList is asked for itself. What it
  // finds ends the banner, and then what is on screen is asked for again, but for what would
  // ask the source: a search and an episode list have a Retry of their own.
  const check = useMutation({
    mutationFn: () => commands.catalog_check_connection(),
    onSuccess: () =>
      client.refetchQueries({
        type: 'active',
        predicate: ({ queryKey }) => !ASKS_SOURCE.includes(String(queryKey[0])),
      }),
  });

  // The banner's buttons go with it, however it went, and the focus one had goes to the heading.
  const [held, holding] = useHeldFocus();
  useLayoutEffect(() => {
    if (!shown && held.current && document.activeElement === document.body) {
      document.querySelector<HTMLElement>('h1')?.focus({ preventScroll: true });
    }
  }, [shown, held]);
  if (!shown) return null;

  return (
    <div {...holding}>
      <Banner
        level="warning"
        action={
          <Button loading={check.isPending} onClick={() => check.mutate()}>
            {t('retry')}
          </Button>
        }
        onDismiss={() => useConnectionStore.setState({ dismissed: true })}
      >
        {t('offline')}
      </Banner>
    </div>
  );
}
