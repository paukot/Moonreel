// SPDX-License-Identifier: GPL-3.0-or-later
// What a tracker's sync is doing, what waits, and what failed and why
// (docs/08-metadata-and-trackers.md, Sync).
import { useMutation, useQuery } from '@tanstack/react-query';
import { RotateCcw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { CommandError } from '../../api/bindings/CommandError';
import type { FailedShow } from '../../api/bindings/FailedShow';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import { commands } from '../../api/commands';
import { toastError } from '../../app/bannerStore';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { titleLang } from '../../features/show/facts';
import { timeAgo, useTimeUntil } from '../../features/time';
import { trackerQueueQuery } from '../../features/trackers/queries';
import { useSyncStore } from '../../features/trackers/syncStore';

/** The rest are a number: they mostly fail for the same reason. */
const SHOWN = 5;

export function SyncState({ account, service }: { account: TrackerAccount; service: string }) {
  const { t } = useTranslation('settings');
  const running = useSyncStore((state) => state[account.tracker]);
  const queue = useQuery(trackerQueueQuery).data?.find((one) => one.tracker === account.tracker);
  const retry = useMutation({
    mutationFn: () => commands.trackers_retry(account.tracker),
    onError: toastError,
  });
  const failed = queue?.failed ?? [];
  const waiting = queue?.waiting ?? 0;
  const more = failed.length - SHOWN;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-caption text-text-secondary">
        <p>
          {running
            ? running.total > 0
              ? t('trackers.syncing_progress', { done: running.done, count: running.total })
              : t('trackers.syncing')
            : account.last_synced_at
              ? t('trackers.last_synced', { when: timeAgo(account.last_synced_at) })
              : t('trackers.never_synced')}
        </p>
        {waiting > 0 && <p>{t('trackers.waiting', { count: waiting })}</p>}
      </div>
      {/* An account that has to sign in again says so itself. */}
      {queue?.error && !running && account.status === 'connected' && (
        <p className="text-body text-danger">{wordsOf(queue.error, service)}</p>
      )}
      {failed.length > 0 && (
        <div className="flex flex-col gap-2 border-t border-border pt-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-label">{t('trackers.failed', { count: failed.length })}</p>
            <Button icon={<RotateCcw />} loading={retry.isPending} onClick={() => retry.mutate()}>
              {t('trackers.retry')}
            </Button>
          </div>
          <ul className="flex flex-col gap-2">
            {failed.slice(0, SHOWN).map((one) => (
              <Failed key={one.show.anilist_id} failed={one} service={service} />
            ))}
          </ul>
          {more > 0 && <p className="text-caption text-text-muted">{t('trackers.failed_more', { count: more })}</p>}
        </div>
      )}
    </div>
  );
}

function Failed({ failed, service }: { failed: FailedShow; service: string }) {
  const { t } = useTranslation('settings');
  const again = useTimeUntil(failed.retry_at);
  const { show } = failed;
  return (
    <li className="flex flex-col gap-0.5">
      <Link
        to={`/show/${show.anilist_id}`}
        lang={titleLang(show.title)}
        className="self-start text-body wrap-anywhere text-text hover:text-accent"
      >
        {show.title || t('trackers.conflict_show', { id: show.anilist_id, service })}
      </Link>
      <span className="flex flex-wrap gap-x-4 text-caption text-text-secondary">
        <span>{wordsOf({ code: failed.error }, service)}</span>
        <span>
          {failed.retry_at === null ? t('trackers.given_up') : again && t('trackers.next_try', { when: again })}
        </span>
      </span>
    </li>
  );
}

const wordsOf = ({ code, params }: Pick<CommandError, 'code' | 'params'>, tracker: string) =>
  errorText({ code, params: { ...params, tracker } }).body;
