// SPDX-License-Identifier: GPL-3.0-or-later
// What can be done about a newer Moonreel, for the banner, its dialog and the About page.
import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AppOffer } from '../../api/bindings/AppOffer';
import type { AppUpdateState } from '../../api/bindings/AppUpdateState';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { PageButton } from '../../components/PageButton';
import { WhatsNew } from '../../components/WhatsNew';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { ProgressBar } from '../../components/ui/ProgressBar';
import { toastError } from '../../app/bannerStore';
import { useSkip } from './useSkip';

/** Installs the version, or leads to its page where this copy cannot. */
export function GetButton({ offer }: { offer: AppOffer }) {
  return offer.can_install ? <InstallButton version={offer.version} /> : <DownloadPageButton offer={offer} />;
}

export function DownloadPageButton({ offer }: { offer: AppOffer }) {
  const { t } = useTranslation('notices');
  return <PageButton address={offer.page}>{t('app_update.open_page')}</PageButton>;
}

function InstallButton({ version }: { version: string }) {
  const { t } = useTranslation('notices');
  return (
    <RestartingButton
      label={t('app_update.install')}
      question={t('app_update.ask', { version })}
      run={commands.updates_install_app}
    />
  );
}

/** Starts the version that is installed. */
export function RestartButton() {
  const { t } = useTranslation('notices');
  return (
    <RestartingButton
      label={t('app_update.restart')}
      question={t('app_update.ask_restart')}
      run={commands.updates_restart_app}
    />
  );
}

/** Asks first where the restart would stop something. How far it is comes as an event. */
function RestartingButton({
  label,
  question,
  run,
}: {
  label: string;
  question: string;
  run: (confirmed: boolean) => Promise<null>;
}) {
  const { t } = useTranslation(['notices', 'common']);
  const [asking, setAsking] = useState(false);
  const [stops, setStops] = useState({ downloads: 0, playing: 0 });
  const restart = useMutation({
    mutationFn: run,
    // What came of it is told by the state, also that nothing did.
    onSuccess: () => setAsking(false),
    onError: (error) => {
      const { code, params } = toIpcError(error);
      const isBusy = code === 'updates.app_busy';
      if (isBusy) setStops({ downloads: Number(params?.downloads ?? 0), playing: Number(params?.playing ?? 0) });
      else toastError(error);
      setAsking(isBusy);
    },
  });
  return (
    <>
      <Button variant="primary" loading={restart.isPending && !asking} onClick={() => restart.mutate(false)}>
        {label}
      </Button>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        title={question}
        busy={restart.isPending}
        actions={
          <>
            <DialogClose render={<Button disabled={restart.isPending} />}>{t('common:cancel')}</DialogClose>
            <Button variant="primary" loading={restart.isPending} onClick={() => restart.mutate(true)}>
              {label}
            </Button>
          </>
        }
      >
        {stops.downloads > 0 && <p>{t('app_update.stops_downloads', { count: stops.downloads })}</p>}
        {stops.playing > 0 && <p>{t('app_update.stops_playback')}</p>}
      </Dialog>
    </>
  );
}

/** Nothing where the version came without its changes. */
export function ChangesDialog({ offer, onLater }: { offer: AppOffer; onLater: () => void }) {
  const { t } = useTranslation('notices');
  const skip = useSkip();
  if (!offer.changes) return null;
  const title = t('app_update.changes', { version: offer.version });
  return (
    <Dialog
      long
      trigger={<Button variant="ghost">{title}</Button>}
      title={title}
      actions={
        <>
          <DialogClose render={<Button variant="ghost" onClick={onLater} />}>{t('app_update.later')}</DialogClose>
          {!offer.skipped && (
            <DialogClose render={<Button onClick={() => skip(offer.version)} />}>{t('app_update.skip')}</DialogClose>
          )}
          <GetButton offer={offer} />
        </>
      }
    >
      <WhatsNew entries={[offer.changes]} />
    </Dialog>
  );
}

/**
 * How much of it is here, and the way to stop it. Nothing once it is all here. The bar is always
 * drawn, where the pressed button was: the second press of a double click would cancel otherwise.
 */
export function DownloadProgress({ state, atEnd }: { state: AppUpdateState; atEnd?: boolean }) {
  const { t } = useTranslation(['notices', 'common']);
  const cancel = useMutation({ mutationFn: commands.updates_cancel_app, onError: toastError });
  if (state.kind !== 'downloading') return null;
  const bar = (
    <ProgressBar
      value={state.total ? state.received / state.total : 0}
      label={t('app_update.progress')}
      className="w-40"
    />
  );
  return (
    <>
      {!atEnd && bar}
      <Button loading={cancel.isPending} onClick={() => cancel.mutate()}>
        {t('common:cancel')}
      </Button>
      {atEnd && bar}
    </>
  );
}
