// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';

/** One line in the place of the lists that could not be loaded (docs/02, Home). */
export function ListingsFailed({ error, busy, onRetry }: { error: unknown; busy: boolean; onRetry: () => void }) {
  const { t } = useTranslation(['common', 'errors']);
  return (
    <div role="alert" className="flex flex-wrap items-center gap-3 wrap-anywhere text-text-secondary">
      <p>{errorText(toIpcError(error)).body}</p>
      <Button loading={busy} onClick={onRetry}>
        {t('retry')}
      </Button>
    </div>
  );
}
