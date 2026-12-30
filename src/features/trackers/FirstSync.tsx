// SPDX-License-Identifier: GPL-3.0-or-later
// Before anything is synced with an account, the user sees what a sync would do
// (docs/08-metadata-and-trackers.md, The first sync).
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { toIpcError } from '../../api/ipc';
import { Button } from '../../components/ui/Button';
import { Skeleton } from '../../components/ui/Skeleton';
import { count } from '../units';
import { trackerErrorText } from './names';
import { trackerCompareQuery } from './queries';
import { putOffFirstSync, useSignInStore } from './signInStore';
import { useSyncStore } from './syncStore';
import { useSyncNow } from './useSyncNow';

export function FirstSync({ tracker, service }: { tracker: TrackerKind; service: string }) {
  const { t } = useTranslation('settings');
  const putOff = useSignInStore((state) => state.putOff[tracker]) ?? false;
  const comparison = useQuery({ ...trackerCompareQuery(tracker), enabled: !putOff });
  const merge = useSyncNow(tracker, service);
  const running = useSyncStore((state) => state[tracker]);
  const found = comparison.data;
  // Any other failure of a sync is told in a toast.
  const refused = merge.error && toIpcError(merge.error).code.startsWith('tracker.') ? merge.error : null;
  const error = refused ?? (found ? null : comparison.error);

  if (putOff) {
    return (
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <p className="text-body text-text-secondary">{t('trackers.first.put_off')}</p>
        <Button onClick={() => putOffFirstSync(tracker, false)}>{t('trackers.first.compare')}</Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      {error && (
        <p role="alert" className="text-body text-danger">
          {trackerErrorText(toIpcError(error), service).body}
        </p>
      )}
      {found ? (
        <>
          <dl className="grid grid-cols-2 gap-3 @sm:grid-cols-4">
            <Shows label={t('trackers.first.only_here')} value={found.only_here} />
            <Shows label={t('trackers.first.only_there', { service })} value={found.only_there} />
            <Shows label={t('trackers.first.equal')} value={found.equal} />
            <Shows label={t('trackers.first.different')} value={found.different} />
          </dl>
          {found.unmatched > 0 && (
            <p className="text-caption text-text-muted">
              {t('trackers.unmatched_toast', { service, count: found.unmatched })}
            </p>
          )}
          <p className="text-body text-text-secondary">{t('trackers.first.what', { service })}</p>
          {running && (
            <p role="status" className="text-caption text-text-secondary">
              {running.total > 0
                ? t('trackers.syncing_progress', { done: running.done, count: running.total })
                : t('trackers.syncing')}
            </p>
          )}
        </>
      ) : (
        !error && (
          <>
            <p role="status" className="text-body text-text-secondary">
              {t('trackers.first.reading')}
            </p>
            <Skeleton className="h-12 rounded-md" />
          </>
        )
      )}
      <div className="flex flex-wrap gap-2">
        {found ? (
          <Button loading={merge.isPending || Boolean(running)} onClick={() => merge.mutate()}>
            {t('trackers.first.merge')}
          </Button>
        ) : (
          error && (
            <Button loading={comparison.isFetching} onClick={() => void comparison.refetch()}>
              {t('trackers.retry')}
            </Button>
          )
        )}
        <Button variant="ghost" disabled={merge.isPending} onClick={() => putOffFirstSync(tracker, true)}>
          {t('trackers.first.not_now')}
        </Button>
      </div>
    </div>
  );
}

function Shows({ label, value }: { label: string; value: number }) {
  return (
    <div className="flex flex-col-reverse justify-end">
      <dt className="text-caption wrap-anywhere text-text-secondary">{label}</dt>
      <dd className="text-heading tabular-nums">{count(value)}</dd>
    </div>
  );
}
