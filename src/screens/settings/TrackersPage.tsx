// SPDX-License-Identifier: GPL-3.0-or-later
// Settings → Trackers: optional two-way OAuth sync for AniList and MyAnimeList
// (docs/08-metadata-and-trackers.md, Trackers).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleAlert, ExternalLink, LogOut, RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { LoginStart } from '../../api/bindings/LoginStart';
import type { SyncConflictRow } from '../../api/bindings/SyncConflictRow';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { commands } from '../../api/commands';
import { onHostEvent } from '../../api/events';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { SettingGroup } from '../../components/SettingGroup';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { showToast } from '../../components/ui/toasts';
import { catalogQuery } from '../../features/show/show';
import { timeAgo } from '../../features/time';
import { SliderRow, SwitchRow } from './rows';

const SERVICES: readonly { kind: TrackerKind; labelKey: 'trackers.anilist' | 'trackers.mal'; redirect: string }[] = [
  { kind: 'anilist', labelKey: 'trackers.anilist', redirect: 'moonreel://auth/anilist' },
  { kind: 'mal', labelKey: 'trackers.mal', redirect: 'moonreel://auth/mal' },
];

export function TrackersPage() {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const status = useQuery({
    queryKey: ['trackers', 'status'],
    queryFn: () => commands.trackers_status(),
  });
  const conflicts = useQuery({
    queryKey: ['trackers', 'conflicts'],
    queryFn: () => commands.trackers_conflicts_list(),
  });

  const resolveConflict = useMutation({
    mutationFn: ({ id, choice }: { id: number; choice: 'local' | 'remote' }) =>
      commands.trackers_conflict_resolve(id, choice),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ['trackers'] });
    },
    onError: (err) => {
      const { title, body } = errorText(toIpcError(err));
      showToast({ level: 'danger', title, message: body });
    },
  });

  const accounts = status.data ?? [];
  const conflictList = conflicts.data ?? [];

  return (
    <>
      <p className="text-body text-text-secondary">{t('trackers.intro')}</p>

      {SERVICES.map(({ kind, labelKey, redirect }) => (
        <TrackerCard
          key={kind}
          kind={kind}
          serviceName={t(labelKey)}
          redirectUri={redirect}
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
  redirectUri,
  account,
}: {
  kind: TrackerKind;
  serviceName: string;
  redirectUri: string;
  account: TrackerAccount | undefined;
}) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const [clientId, setClientId] = useState(account?.client_id ?? '');
  const [clientIdDirty, setClientIdDirty] = useState(false);
  const [pendingLogin, setPendingLogin] = useState<LoginStart | null>(null);
  const [credential, setCredential] = useState('');
  const effectiveClientId = clientIdDirty ? clientId : (account?.client_id ?? clientId);

  const onError = (err: unknown) => {
    const { title, body } = errorText(toIpcError(err));
    showToast({ level: 'danger', title, message: body });
  };

  const begin = useMutation({
    mutationFn: () => commands.trackers_begin_login(kind, effectiveClientId || null),
    onSuccess: (started) => {
      setPendingLogin(started);
      void commands.app_open_external(started.authorize_url).catch(() => undefined);
    },
    onError,
  });

  // Automatically complete OAuth when a `moonreel://auth/<kind>` deep link arrives.
  useEffect(() => {
    if (!pendingLogin) return;
    let active = true;
    const listening = onHostEvent('moonreel://auth/callback', ({ raw_url }) => {
      if (!active || !raw_url.startsWith(`moonreel://auth/${kind}`)) return;
      try {
        const parsed = new URL(raw_url);
        const hashParams = new URLSearchParams(parsed.hash.replace(/^#/, ''));
        // Any program can open this link. Only an answer that names a state is passed on:
        // the host compares it with the one it sent.
        const state = hashParams.get('state') ?? parsed.searchParams.get('state');
        if (!state) return;
        if (kind === 'anilist') {
          const token = hashParams.get('access_token') ?? parsed.searchParams.get('access_token');
          if (token) {
            setCredential(token);
            void commands
              .trackers_finish_login(kind, { kind: 'token', access_token: token, state }, effectiveClientId || null)
              .then((saved) => {
                if (!active) return;
                setPendingLogin(null);
                setCredential('');
                void client.invalidateQueries({ queryKey: ['trackers'] });
                showToast({
                  level: 'success',
                  message: t('trackers.connected_as', { username: saved.username || serviceName }),
                });
              })
              .catch(onError);
          }
        } else {
          const code = parsed.searchParams.get('code');
          if (code) {
            setCredential(code);
            void commands
              .trackers_finish_login(
                kind,
                { kind: 'code', code, state, client_id: effectiveClientId || null },
                effectiveClientId || null,
              )
              .then((saved) => {
                if (!active) return;
                setPendingLogin(null);
                setCredential('');
                void client.invalidateQueries({ queryKey: ['trackers'] });
                showToast({
                  level: 'success',
                  message: t('trackers.connected_as', { username: saved.username || serviceName }),
                });
              })
              .catch(onError);
          }
        }
      } catch {
        // Ignore malformed callback URL; manual paste box remains available.
      }
    });
    return () => {
      active = false;
      listening.then((stop) => stop()).catch(() => undefined);
    };
  }, [client, effectiveClientId, kind, pendingLogin, serviceName, t]);

  const finish = useMutation({
    mutationFn: () => {
      // Typed in by hand, so there is no state to name.
      const payload =
        kind === 'anilist'
          ? ({ kind: 'token', access_token: credential.trim(), state: null } as const)
          : ({
              kind: 'code',
              code: credential.trim(),
              state: null,
              client_id: effectiveClientId.trim() || null,
            } as const);
      return commands.trackers_finish_login(kind, payload, effectiveClientId.trim() || null);
    },
    onSuccess: () => {
      setPendingLogin(null);
      setCredential('');
      void client.invalidateQueries({ queryKey: ['trackers'] });
    },
    onError,
  });

  const syncNow = useMutation({
    mutationFn: () => commands.trackers_sync_now(kind),
    onSuccess: (report) => {
      void client.invalidateQueries({ queryKey: ['trackers'] });
      showToast({
        level: 'success',
        message: t('trackers.synced_toast', {
          service: serviceName,
          pulled: report.pulled,
          pushed: report.pushed,
          merged: report.merged,
        }),
      });
      if (report.unmatched > 0) {
        showToast({
          level: 'warning',
          message: t('trackers.unmatched_toast', { service: serviceName, count: report.unmatched }),
        });
      }
    },
    onError,
  });

  const disconnect = useMutation({
    mutationFn: () => commands.trackers_disconnect(kind),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ['trackers'] });
    },
    onError,
  });

  return (
    <SettingGroup title={serviceName}>
      <li className="flex flex-col gap-4 p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-col gap-1">
            <div className="flex items-center gap-2">
              <span className="text-body-lg">
                {account ? t('trackers.connected_as', { username: account.username }) : t('trackers.not_connected')}
              </span>
              {account?.status === 'needs_auth' && <Badge icon={<CircleAlert />}>{t('trackers.needs_auth')}</Badge>}
              {account?.status === 'client_revoked' && (
                <Badge icon={<CircleAlert />}>{t('trackers.client_revoked')}</Badge>
              )}
            </div>
            {account && (
              <p className="text-caption text-text-muted">
                {account.last_synced_at
                  ? t('trackers.last_synced', { when: timeAgo(account.last_synced_at) })
                  : t('trackers.never_synced')}
              </p>
            )}
          </div>

          {account && (
            <div className="flex items-center gap-2">
              <Button
                variant="primary"
                icon={<RefreshCw />}
                loading={syncNow.isPending}
                onClick={() => syncNow.mutate()}
              >
                {t('trackers.sync_now')}
              </Button>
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

        {!account && (
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-end gap-3">
              <div className="min-w-60 flex-1">
                <Input
                  label={t('trackers.client_id')}
                  placeholder={t('trackers.client_id_placeholder')}
                  value={effectiveClientId}
                  onValueChange={(next) => {
                    setClientId(next);
                    setClientIdDirty(true);
                  }}
                />
              </div>
              <Button
                variant="primary"
                icon={<ExternalLink />}
                loading={begin.isPending}
                onClick={() => begin.mutate()}
              >
                {t('trackers.sign_in', { service: serviceName })}
              </Button>
            </div>
            <p className="text-caption text-text-muted">{t('trackers.redirect_hint', { uri: redirectUri })}</p>

            {pendingLogin && (
              <div className="flex flex-wrap items-end gap-3 border-t border-border pt-3">
                <div className="min-w-60 flex-1">
                  <Input
                    label={kind === 'anilist' ? t('trackers.paste_token') : t('trackers.paste_code')}
                    value={credential}
                    onValueChange={setCredential}
                  />
                </div>
                <Button
                  variant="primary"
                  disabled={credential.trim().length === 0}
                  loading={finish.isPending}
                  onClick={() => finish.mutate()}
                >
                  {t('trackers.complete_sign_in')}
                </Button>
              </div>
            )}
          </div>
        )}
      </li>
    </SettingGroup>
  );
}
