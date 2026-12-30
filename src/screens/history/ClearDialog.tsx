// SPDX-License-Identifier: GPL-3.0-or-later
// What "Clear…" forgets (docs/07, Rules the schema cannot express).
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState, type ButtonHTMLAttributes } from 'react';
import { useTranslation } from 'react-i18next';
import type { ClearScope } from '../../api/bindings/ClearScope';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { RadioGroup } from '../../components/ui/RadioGroup';
import { showToast } from '../../components/ui/toasts';

// Named in full, so that the check of the translation files finds them.
const SCOPES = {
  events: ['dialog.events', 'dialog.events_kept'],
  progress: ['dialog.progress', 'dialog.progress_kept'],
  searches: ['dialog.searches', 'dialog.searches_kept'],
  all: ['dialog.all', 'dialog.all_kept'],
} as const satisfies Record<ClearScope, readonly [string, string]>;

/** Everything that shows what a scope can forget. */
const SHOWN = [
  ['history_list'],
  ['library_list'],
  ['catalog_show'],
  ['catalog_rows'],
  ['catalog_taste'],
  ['history_recent_searches'],
];

export function ClearDialog({
  trigger,
}: {
  /** What ties the button to words beside it, where it stands in a row of the settings. */
  trigger?: ButtonHTMLAttributes<HTMLButtonElement>;
}) {
  const { t } = useTranslation(['history', 'common', 'errors']);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [scope, setScope] = useState<ClearScope>('events');
  const clear = useMutation({
    mutationFn: (what: ClearScope) => commands.history_clear(what),
    // On the mutation itself, so that it happens also after the page was left.
    onSuccess: () => {
      setOpen(false);
      for (const queryKey of SHOWN) void client.invalidateQueries({ queryKey });
    },
    onError: (error) => {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    },
  });

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        // The mildest one is offered each time.
        if (next) setScope('events');
      }}
      trigger={<Button {...trigger}>{t('clear')}</Button>}
      title={t('dialog.title')}
      busy={clear.isPending}
      actions={
        <>
          <DialogClose render={<Button disabled={clear.isPending} />}>{t('common:cancel')}</DialogClose>
          <Button variant="danger" loading={clear.isPending} onClick={() => clear.mutate(scope)}>
            {t('dialog.confirm')}
          </Button>
        </>
      }
    >
      <RadioGroup
        label={t('dialog.what')}
        hideLabel
        stacked
        options={(Object.keys(SCOPES) as ClearScope[]).map((value) => ({
          value,
          label: (
            <span className="flex flex-col py-1">
              <span>{t(SCOPES[value][0])}</span>
              <span className="text-caption text-text-muted">{t(SCOPES[value][1])}</span>
            </span>
          ),
        }))}
        value={scope}
        onChange={setScope}
      />
    </Dialog>
  );
}
