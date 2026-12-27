// SPDX-License-Identifier: GPL-3.0-or-later
// Why nothing can be downloaded, where that is so.
import { useTranslation } from 'react-i18next';
import type { SetupStatus } from '../../api/bindings/SetupStatus';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { isAnythingMissing } from './tools';

export function ListNotice(props: { status: SetupStatus; hasPlayer: boolean; busy: boolean; onRetry: () => void }) {
  const { status, hasPlayer, busy, onRetry } = props;
  const { t } = useTranslation(['setup', 'common', 'errors']);
  const { list, tools } = status;
  const without = isAnythingMissing(tools, hasPlayer) && (
    <p className="text-text-secondary">{t('tools.list.without')}</p>
  );
  if (tools.some((tool) => tool.no_download === 'disabled')) {
    return <p className="text-text-secondary">{t('tools.list.disabled')}</p>;
  }
  if (list.state === 'untrusted') {
    return (
      <div className="flex flex-col gap-1">
        <p className="text-text-secondary">{t('tools.list.untrusted')}</p>
        {without}
      </div>
    );
  }
  if (list.state === 'loading') {
    return (
      <p role="status" className="text-text-secondary">
        {t('tools.list.loading')}
      </p>
    );
  }
  if (list.state !== 'unavailable') return null;
  return (
    <div role="alert" className="flex flex-col items-start gap-2 rounded-md bg-surface-2 p-4 wrap-anywhere">
      {/* The one list serves the engine and the tools, and the host's words speak of the engine. */}
      <p>
        {list.error.code === 'updates.manifest_unreachable' ? t('tools.list.unreachable') : errorText(list.error).body}
      </p>
      {without}
      <Button loading={busy} onClick={onRetry}>
        {t('common:retry')}
      </Button>
    </div>
  );
}
