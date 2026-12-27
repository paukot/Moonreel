// SPDX-License-Identifier: GPL-3.0-or-later
// What clears, deletes or replaces data is asked about first, with the safe button under the
// focus (docs/07, Reset and uninstall).
import { useMutation, useQueryClient, type MutationScope } from '@tanstack/react-query';
import { useState, type ReactElement, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { toIpcError } from '../api/ipc';
import { errorText } from '../app/errorText';
import { Button } from './ui/Button';
import { Dialog, DialogClose } from './ui/Dialog';
import { showToast } from './ui/toasts';

export interface ConfirmWords {
  trigger: ReactElement;
  title: string;
  /** The button that does it. */
  confirm: string;
  children: ReactNode;
}

interface ConfirmDialogProps extends ConfirmWords {
  run: () => Promise<unknown>;
  /** Said when it is done. Without words the app ends with it, and the dialog stays. */
  done?: string;
  danger?: boolean;
  /** The writes that have to be over first. */
  scope?: MutationScope;
  /** After it was done and everything was read anew. */
  onDone?: () => void;
}

export function ConfirmDialog(props: ConfirmDialogProps) {
  const { trigger, title, confirm, children, run, done, danger, scope, onDone } = props;
  const { t } = useTranslation(['common', 'errors']);
  const client = useQueryClient();
  const [asking, setAsking] = useState(false);
  const act = useMutation({
    mutationFn: run,
    scope,
    onSuccess: async () => {
      if (done === undefined) return;
      // Anything on a page may be of what was cleared.
      await client.invalidateQueries();
      setAsking(false);
      showToast({ level: 'success', message: done });
      onDone?.();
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
