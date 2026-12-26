// SPDX-License-Identifier: GPL-3.0-or-later
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../api/ipc';
import { Banner } from '../components/ui/Banner';
import { Button } from '../components/ui/Button';
import { useConnectionStore } from './connection';
import { errorText } from './errorText';
import { useBootstrap } from './queries';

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
  const shown = useConnectionStore((state) => !state.online && !state.dismissed);
  if (!shown) return null;

  // The button goes with the banner, and the focus it has then goes to the heading.
  const dismiss = () => {
    useConnectionStore.setState({ dismissed: true });
    document.querySelector<HTMLElement>('h1')?.focus();
  };
  return (
    <Banner
      level="warning"
      // Asks again for all that is on screen. The first that gets through ends the banner.
      action={<Button onClick={() => void client.refetchQueries({ type: 'active' })}>{t('retry')}</Button>}
      onDismiss={dismiss}
    >
      {t('offline')}
    </Banner>
  );
}
