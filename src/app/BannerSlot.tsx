// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../api/ipc';
import { Banner } from '../components/ui/Banner';
import { errorText } from './errorText';
import { useBootstrap } from './queries';

/**
 * At most one banner. docs/02 (App shell) ranks them, and data that cannot be used comes
 * first: a newer Moonreel wrote it, or it cannot be read at all.
 */
export function BannerSlot() {
  // Redraws the text when the language changes.
  useTranslation('errors');
  const bootstrap = useBootstrap();
  const error = bootstrap.data?.storage_error ?? (bootstrap.error && toIpcError(bootstrap.error));
  if (!error) return null;

  const { body, code } = errorText(error);
  return (
    <Banner level="blocking">
      {body} {code && <span className="text-caption text-text-muted">{code}</span>}
    </Banner>
  );
}
