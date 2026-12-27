// SPDX-License-Identifier: GPL-3.0-or-later
// What the diagnostics file holds is said before it is written (docs/10, Diagnostics bundle).
import { useMutation } from '@tanstack/react-query';
import { CircleAlert } from 'lucide-react';
import { useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Checkbox } from '../../components/ui/Checkbox';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';

export function ExportDiagnosticsDialog({ trigger }: { trigger: ReactElement }) {
  const { t } = useTranslation(['common', 'errors']);
  const [open, setOpen] = useState(false);
  const [removeTitles, setRemoveTitles] = useState(true);
  const save = useMutation({
    mutationFn: (remove: boolean) => commands.app_export_diagnostics(remove),
    onSuccess: (written) => {
      // Without a file the dialog of the system was closed, and this one stays.
      if (!written) return;
      setOpen(false);
      showToast({ level: 'success', message: t('diagnostics.saved') });
    },
  });
  const change = (next: boolean) => {
    if (next) {
      save.reset();
      setRemoveTitles(true);
    }
    setOpen(next);
  };

  return (
    <Dialog
      trigger={trigger}
      open={open}
      onOpenChange={change}
      title={t('diagnostics.title')}
      busy={save.isPending}
      actions={
        <>
          <DialogClose render={<Button disabled={save.isPending} />}>{t('cancel')}</DialogClose>
          <Button loading={save.isPending} onClick={() => save.mutate(removeTitles)}>
            {t('diagnostics.export')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <p>{t('diagnostics.holds')}</p>
        <p>{t('diagnostics.safety')}</p>
        <Checkbox label={t('diagnostics.remove_titles')} checked={removeTitles} onChange={setRemoveTitles} />
        {save.isError && (
          <p role="alert" className="flex items-start gap-2 text-danger">
            <CircleAlert className="shrink-0" />
            {errorText(toIpcError(save.error)).body}
          </p>
        )}
      </div>
    </Dialog>
  );
}
