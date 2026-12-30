// SPDX-License-Identifier: GPL-3.0-or-later
// Signing in to a tracker: one button, and the browser does the rest
// (docs/08-metadata-and-trackers.md, Signing in).
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ExternalLink } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { toastError } from '../../app/bannerStore';
import { settingsQuery, useSettings } from '../../app/queries';
import { Button } from '../../components/ui/Button';
import { Input } from '../../components/ui/Input';
import { showToast } from '../../components/ui/toasts';
import { trackerErrorText } from './names';
import { accountChanged, trackerAccountsQuery, trackerClientsQuery } from './queries';
import { signInOver, signInStarted, useSignInStore } from './signInStore';

/** After this long without an answer the page says that there is another way. */
const LATE_MS = 2 * 60_000;

const OWN_ID = { anilist: 'trackers.anilist_client_id', mal: 'trackers.mal_client_id' } as const;

/** `ownClient` offers to sign in through a client that the user has registered. */
export function SignIn({
  tracker,
  service,
  ownClient = false,
}: {
  tracker: TrackerKind;
  service: string;
  ownClient?: boolean;
}) {
  const waiting = useSignInStore((state) => state.waiting[tracker]);
  return waiting ? (
    <Waits key={waiting.since} tracker={tracker} service={service} />
  ) : (
    <Start tracker={tracker} service={service} ownClient={ownClient} />
  );
}

function Start({ tracker, service, ownClient }: { tracker: TrackerKind; service: string; ownClient: boolean }) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const formId = useId();
  const settings = useSettings().data;
  const way = useQuery(trackerClientsQuery).data?.find((one) => one.tracker === tracker);
  // Another client is the only way on then.
  const revoked = useQuery(trackerAccountsQuery).data?.some(
    (one) => one.tracker === tracker && one.status === 'client_revoked',
  );
  const [turned, setTurned] = useState<boolean>();
  const opened = turned ?? revoked ?? false;
  const [typed, setTyped] = useState<string>();
  const stored = settings?.[OWN_ID[tracker]] ?? '';
  const own = (typed ?? stored).trim();
  // Without a client of Moonreel's there is no other way, and an own one is not hidden.
  const open = ownClient && (opened || stored !== '' || way?.built_in === false);

  const begin = useMutation({
    mutationFn: async () => {
      if (own !== stored) {
        await commands.settings_set(OWN_ID[tracker], own);
        await client.invalidateQueries({ queryKey: settingsQuery.queryKey });
      }
      return commands.trackers_begin_login(tracker);
    },
    onSuccess: (login) => {
      signInStarted(login);
      void commands.app_open_external(login.authorize_url).catch(toastError);
    },
    onError: (error) => tellError(error, service),
  });

  if (!way || !settings) return null;
  const form = open && (
    <div id={formId} className="flex flex-col gap-2">
      <Input
        className="max-w-96"
        label={t('trackers.client_id')}
        hint={way.built_in && !(revoked && stored === '') ? t('trackers.client_id_empty') : undefined}
        value={typed ?? stored}
        onValueChange={setTyped}
        spellCheck={false}
        autoComplete="off"
      />
      <div className="text-caption text-text-secondary">
        <p>{t('trackers.redirects', { service, count: way.redirects.length })}</p>
        <ul>
          {way.redirects.map((address) => (
            <li key={address} className="wrap-anywhere text-text select-text">
              {address}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
  return (
    <div className="flex flex-col gap-3">
      {!way.built_in && form}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          icon={<ExternalLink />}
          loading={begin.isPending}
          disabled={!way.built_in && own === ''}
          onClick={() => begin.mutate()}
        >
          {t('trackers.sign_in', { service })}
        </Button>
        {ownClient && way.built_in && stored === '' && (
          <Button variant="ghost" aria-expanded={open} aria-controls={formId} onClick={() => setTurned(!opened)}>
            {t('trackers.own_client')}
          </Button>
        )}
      </div>
      {way.built_in && form}
    </div>
  );
}

function Waits({ tracker, service }: { tracker: TrackerKind; service: string }) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  const login = useSignInStore((state) => state.waiting[tracker]);
  const since = login?.since ?? 0;
  const [late, setLate] = useState(() => Date.now() - since >= LATE_MS);
  const [pasting, setPasting] = useState(false);
  const [pasted, setPasted] = useState('');

  useEffect(() => {
    const timer = setTimeout(() => setLate(true), Math.max(0, since + LATE_MS - Date.now()));
    return () => clearTimeout(timer);
  }, [since]);

  const finish = useMutation({
    mutationFn: () => commands.trackers_finish_login(tracker, pasted),
    onSuccess: () => accountChanged(client, tracker),
    onError: (error) => {
      // The host does not wait for this one any longer.
      signInOver(tracker);
      tellError(error, service);
    },
  });

  const paste = () => {
    setPasting(true);
    if (login?.paste_url) void commands.app_open_external(login.paste_url).catch(toastError);
  };

  return (
    <div className="flex flex-col gap-3">
      <p role="status" className="text-body text-text-secondary">
        {late && !pasting ? t('trackers.waiting_late', { service }) : t('trackers.waiting_browser', { service })}
      </p>
      {pasting && (
        <div className="flex flex-wrap items-end gap-2">
          <Input
            autoFocus
            className="min-w-60 flex-1"
            label={t(tracker === 'anilist' ? 'trackers.paste_token' : 'trackers.paste_code')}
            value={pasted}
            onValueChange={setPasted}
            spellCheck={false}
            autoComplete="off"
          />
          <Button disabled={pasted.trim() === ''} loading={finish.isPending} onClick={() => finish.mutate()}>
            {t('trackers.complete_sign_in')}
          </Button>
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        {!pasting && (
          <Button onClick={paste}>{t(login?.paste_url ? 'trackers.copy_token' : 'trackers.paste_instead')}</Button>
        )}
        <Button variant="ghost" onClick={() => signInOver(tracker)}>
          {t('trackers.stop_waiting')}
        </Button>
      </div>
    </div>
  );
}

function tellError(error: unknown, service: string) {
  const { title, body } = trackerErrorText(toIpcError(error), service);
  showToast({ level: 'danger', title, message: body });
}
