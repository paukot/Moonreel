// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Trackers: optional two-way OAuth sync for AniList and MyAnimeList
// (docs/08-metadata-and-trackers.md, Trackers).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleAlert, LogOut, RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { SyncConflictRow } from '../../api/bindings/SyncConflictRow';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { commands } from '../../api/commands';
import { toastError } from '../../app/bannerStore';
import { SettingGroup } from '../../components/SettingGroup';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { catalogQuery } from '../../features/show/show';
import { longDate } from '../../features/time';
import { FirstSync } from '../../features/trackers/FirstSync';
import { accountChanged, trackerAccountsQuery, trackerConflictsQuery, TRACKERS } from '../../features/trackers/queries';
import { SignIn } from '../../features/trackers/SignIn';
import { useSyncStore } from '../../features/trackers/syncStore';
import { useSyncNow } from '../../features/trackers/useSyncNow';
import { SliderRow, SwitchRow } from './rows';
import { SyncState } from './SyncState';

const SERVICES = [
  { kind: 'anilist', labelKey: 'trackers.anilist' },
  { kind: 'mal', labelKey: 'trackers.mal' },
] as const;

/** From when on a sign-in that ends is offered anew, as the notification says it. */
const SOON_MS = 14 * 24 * 60 * 60_000;

export function TrackersPage() {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const status = useQuery(trackerAccountsQuery);
  const conflicts = useQuery(trackerConflictsQuery);

  const resolveConflict = useMutation({
    mutationFn: ({ id, choice }: { id: number; choice: 'local' | 'remote' }) =>
      commands.trackers_conflict_resolve(id, choice),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: TRACKERS });
    },
    onError: toastError,
  });

  const accounts = status.data ?? [];
  const conflictList = conflicts.data ?? [];

  return (
    <>
      <p className="text-body text-text-secondary">{t('trackers.intro')}</p>

      {SERVICES.map(({ kind, labelKey }) => (
        <TrackerCard
          key={kind}
          kind={kind}
          serviceName={t(labelKey)}
          account={accounts.find((a) => a.tracker === kind)}
        />
      ))}

      <SettingGroup title={t('trackers.preferences.title')}>
        <SwitchRow
          setting="trackers.push_on_watch"
          label={t('trackers.preferences.push_on_watch.label')}
          help={t('trackers.preferences.push_on_watch.help')}
        />
        <SwitchRow
          setting="trackers.sync_scores"
          label={t('trackers.preferences.sync_scores.label')}
          help={t('trackers.preferences.sync_scores.help')}
        />
        <SliderRow
          setting="trackers.pull_interval_min"
          label={t('trackers.preferences.pull_interval.label')}
          help={t('trackers.preferences.pull_interval.help')}
          min={15}
          max={240}
          step={15}
          format={(count) => t('trackers.preferences.pull_interval.minutes', { count })}
        />
      </SettingGroup>

      {conflictList.length > 0 && (
        <SettingGroup title={t('trackers.conflicts_title')}>
          {conflictList.map((conflict) => (
            <ConflictItem
              key={conflict.id}
              conflict={conflict}
              busy={resolveConflict.isPending}
              onResolve={(choice) => resolveConflict.mutate({ id: conflict.id, choice })}
            />
          ))}
        </SettingGroup>
      )}
    </>
  );
}

interface ParsedEntry {
  status?: string;
  progress?: number;
  score?: number | null;
}

function parseEntryJson(raw: string | null): ParsedEntry | null {
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as ParsedEntry | null;
    return parsed && typeof parsed === 'object' ? parsed : null;
  } catch {
    return null;
  }
}

function ConflictItem({
  conflict,
  busy,
  onResolve,
}: {
  conflict: SyncConflictRow;
  busy: boolean;
  onResolve: (choice: 'local' | 'remote') => void;
}) {
  const { t } = useTranslation('settings');
  const show = useQuery(catalogQuery({ anilist: conflict.anilist_id }));
  const local = parseEntryJson(conflict.local_json);
  const remote = parseEntryJson(conflict.remote_json);
  const title =
    show.data?.info?.title_english ??
    show.data?.info?.title_romaji ??
    show.data?.title ??
    t('trackers.conflict_show', {
      id: conflict.anilist_id,
      service: t(conflict.tracker === 'anilist' ? 'trackers.anilist' : 'trackers.mal'),
    });
  const serviceName = t(conflict.tracker === 'anilist' ? 'trackers.anilist' : 'trackers.mal');

  return (
    <li className="flex flex-col gap-3 p-4">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <Link to={`/show/${conflict.anilist_id}`} className="text-body-lg font-medium text-text hover:text-accent">
              {title}
            </Link>
            <Badge icon={<CircleAlert />}>{serviceName}</Badge>
          </div>
          <div className="mt-1.5 flex flex-wrap gap-4 text-caption text-text-secondary">
            {local && (
              <span>
                {t('trackers.conflict_local_summary', {
                  status: local.status ?? '—',
                  progress: local.progress ?? 0,
                  score: local.score ?? '—',
                })}
              </span>
            )}
            <span>
              {remote
                ? t('trackers.conflict_remote_summary', {
                    status: remote.status ?? '—',
                    progress: remote.progress ?? 0,
                    score: remote.score ?? '—',
                  })
                : t('trackers.conflict_remote_deleted')}
            </span>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button loading={busy} onClick={() => onResolve('local')}>
            {t('trackers.keep_local')}
          </Button>
          <Button variant="primary" loading={busy} onClick={() => onResolve('remote')}>
            {t('trackers.keep_remote')}
          </Button>
        </div>
      </div>
    </li>
  );
}

function TrackerCard({
  kind,
  serviceName,
  account,
}: {
  kind: TrackerKind;
  serviceName: string;
  account: TrackerAccount | undefined;
}) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const isRunning = useSyncStore((state) => Boolean(state[kind]));
  const syncNow = useSyncNow(kind, serviceName);
  const disconnect = useMutation({
    mutationFn: () => commands.trackers_disconnect(kind),
    onSuccess: () => accountChanged(client, kind),
    onError: toastError,
  });

  const connected = account?.status === 'connected';
  const until = connected ? account.signed_in_until : null;
  const [drawnAt] = useState(Date.now);
  const ends = until !== null && until * 1000 - drawnAt < SOON_MS;

  return (
    <SettingGroup title={serviceName}>
      <li className="flex flex-col gap-4 p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 flex-col gap-1">
            <p className="text-body-lg wrap-anywhere">
              {account ? t('trackers.connected_as', { username: account.username }) : t('trackers.not_connected')}
            </p>
            {account?.status === 'needs_auth' && <Badge icon={<CircleAlert />}>{t('trackers.needs_auth')}</Badge>}
            {account?.status === 'client_revoked' && (
              <Badge icon={<CircleAlert />}>{t('trackers.client_revoked', { service: serviceName })}</Badge>
            )}
            {ends && (
              <p className="text-caption text-text-secondary">{t('trackers.until', { date: longDate(until) })}</p>
            )}
          </div>

          {account && (
            <div className="flex flex-wrap items-center gap-2">
              {connected && account.last_synced_at !== null && (
                <Button icon={<RefreshCw />} loading={syncNow.isPending || isRunning} onClick={() => syncNow.mutate()}>
                  {t('trackers.sync_now')}
                </Button>
              )}
              <Button
                variant="ghost"
                icon={<LogOut />}
                loading={disconnect.isPending}
                onClick={() => disconnect.mutate()}
              >
                {t('trackers.disconnect')}
              </Button>
            </div>
          )}
        </div>

        {(!connected || ends) && <SignIn tracker={kind} service={serviceName} ownClient />}
        {account &&
          (connected && account.last_synced_at === null ? (
            <FirstSync tracker={kind} service={serviceName} />
          ) : (
            <SyncState account={account} service={serviceName} />
          ))}
      </li>
    </SettingGroup>
  );
}
