// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQueryClient } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation } from 'react-router';
import type { AppUpdate } from '../api/bindings/AppUpdate';
import type { CommandError } from '../api/bindings/CommandError';
import { commands } from '../api/commands';
import { toIpcError } from '../api/ipc';
import { Banner } from '../components/ui/Banner';
import { Button } from '../components/ui/Button';
import { useFocusAfter } from '../components/useHeldFocus';
import { isPutAway, stageOf, topicOf, UPDATES_PAGE } from '../features/updates/state';
import { UpdateBanner } from '../features/updates/UpdateBanner';
import { useBannerStore } from './bannerStore';
import { offline, useConnectionStore } from './connection';
import { errorText } from './errorText';
import { useBootstrap } from './queries';

/**
 * At most one banner. docs/02 (App shell) ranks them, and data that cannot be used comes
 * first: a newer Moonreel wrote it, or it cannot be read at all. Being offline comes last.
 */
export function BannerSlot() {
  // Redraws the text when the language changes.
  useTranslation(['errors', 'notices']);
  // A banner's buttons go with it, however it went, and the focus one had goes to the heading.
  const holding = useFocusAfter(() => document.querySelector<HTMLElement>('h1'));
  return (
    <div {...holding} className="pointer-events-auto relative z-(--z-banner) mx-(--page-padding) mt-2 empty:hidden">
      {useBanner()}
    </div>
  );
}

function useBanner(): ReactNode {
  const bootstrap = useBootstrap();
  const error = bootstrap.data?.storage_error ?? (bootstrap.error && toIpcError(bootstrap.error));
  const update = useAppUpdate(bootstrap.data?.app_update);
  const isOffline = useConnectionStore((state) => offline(state) && !state.dismissed);

  if (error) return <Unusable error={error} />;
  if (update) return <UpdateBanner update={update} />;
  return isOffline ? <Offline /> : null;
}

/** A newer Moonreel, unless it was put away or skipped. The Updates page tells of it itself. */
function useAppUpdate(update: AppUpdate | null | undefined) {
  const putAway = useBannerStore((store) => store.update);
  const { pathname } = useLocation();
  if (!update || pathname === UPDATES_PAGE || isPutAway(putAway, topicOf(update))) return undefined;
  const stage = stageOf(update);
  return stage === 'none' || (stage === 'offer' && update.offer?.skipped) ? undefined : update;
}

function Unusable({ error }: { error: CommandError }) {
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
  const check = useMutation({
    mutationFn: () => commands.catalog_check_connection(),
    onSuccess: () => client.refetchQueries({ type: 'active' }),
  });

  return (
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
  );
}
