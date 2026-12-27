// SPDX-License-Identifier: GPL-3.0-or-later
// What clears or deletes, each asked about first, with the safe button under the focus
// (docs/07, Reset and uninstall).
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState, type ReactElement, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { usePageSettings, WRITES } from './useSetting';

interface Words {
  trigger: ReactElement;
  title: string;
  /** The button that does it. */
  confirm: string;
  children: ReactNode;
}

interface ConfirmedProps extends Words {
  run: () => Promise<unknown>;
  /** Said when it is done. Without words the app ends with it, and the dialog stays. */
  done?: string;
  danger?: boolean;
}

function Confirmed({ trigger, title, confirm, children, run, done, danger }: ConfirmedProps) {
  const { t } = useTranslation(['common', 'errors']);
  const client = useQueryClient();
  const [asking, setAsking] = useState(false);
  const act = useMutation({
    mutationFn: run,
    // After the writes that are still on their way.
    scope: WRITES,
    onSuccess: async () => {
      if (done === undefined) return;
      // Anything on a page may be of what was cleared.
      await client.invalidateQueries();
      setAsking(false);
      showToast({ level: 'success', message: done });
    },
    onError: (error) => {
      setAsking(false);
      const { title: heading, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title: heading, message: body });
    },
  });
  const busy = act.isPending || (done === undefined && act.isSuccess);

  return (
    <Dialog
      trigger={trigger}
      open={asking}
      onOpenChange={setAsking}
      title={title}
      busy={busy}
      actions={
        <>
          <DialogClose render={<Button disabled={busy} />}>{t('cancel')}</DialogClose>
          <Button variant={danger ? 'danger' : undefined} loading={busy} onClick={() => act.mutate()}>
            {confirm}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  );
}

export function ClearImages({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.clear_images.title')}
      confirm={t('advanced.clear_images.confirm')}
      run={() => commands.app_reset('image_cache')}
      done={t('advanced.clear_images.done')}
    >
      <p>{t('advanced.clear_images.body')}</p>
    </Confirmed>
  );
}

export function ClearMetadata({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.clear_metadata.title')}
      confirm={t('advanced.clear_metadata.confirm')}
      run={() => commands.app_reset('metadata_cache')}
      done={t('advanced.clear_metadata.done')}
    >
      <p>{t('advanced.clear_metadata.body')}</p>
    </Confirmed>
  );
}

export function ResetSettings({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.reset_all.title')}
      confirm={t('advanced.reset_all.confirm')}
      run={() => commands.settings_reset()}
      done={t('advanced.reset_all.done')}
      danger
    >
      <p>{t('advanced.reset_all.body')}</p>
    </Confirmed>
  );
}

export function DeleteAllData({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation('settings');
  const folder = usePageSettings()['downloads.folder'];
  return (
    <Confirmed
      trigger={trigger}
      title={t('advanced.delete_all.title')}
      confirm={t('advanced.delete_all.confirm')}
      run={() => commands.app_reset('everything')}
      danger
    >
      <div className="flex flex-col gap-3">
        <p>{t('advanced.delete_all.goes')}</p>
        <p>{t('advanced.delete_all.downloads', { folder })}</p>
        <p>{t('advanced.delete_all.stays')}</p>
      </div>
    </Confirmed>
  );
}
