// SPDX-License-Identifier: GPL-3.0-or-later
// Asks before a show is taken off the watchlist (docs/07, Rules the schema cannot express).
import { useState } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import { titleLang } from '../features/show/facts';
import { Button } from './ui/Button';
import { Checkbox } from './ui/Checkbox';
import { Dialog, DialogClose, type DialogProps } from './ui/Dialog';

export function RemoveDialog({
  title,
  open,
  onOpenChange,
  onRemove,
  returnFocus,
}: {
  /** The show's title, named in the question. */
  title: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRemove: (forgetProgress: boolean) => void;
  returnFocus?: DialogProps['returnFocus'];
}) {
  const { t } = useTranslation(['show', 'common']);
  const [forget, setForget] = useState(false);
  // Asked anew each time: a tick that was thought better of is not kept.
  const [was, setWas] = useState(open);
  if (open !== was) {
    setWas(open);
    if (open) setForget(false);
  }

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('watchlist.remove_title')}
      returnFocus={returnFocus}
      actions={
        <>
          <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
          <Button
            variant="danger"
            onClick={() => {
              onOpenChange(false);
              onRemove(forget);
            }}
          >
            {t('watchlist.remove')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-2">
        <p>
          {/* The title is data: put in as an element of its own, and never read as markup. */}
          <Trans
            t={t}
            i18nKey="watchlist.remove_body"
            components={[
              <span key="title" lang={titleLang(title)}>
                {title}
              </span>,
            ]}
          />
        </p>
        <Checkbox label={t('watchlist.forget')} checked={forget} onChange={setForget} />
      </div>
    </Dialog>
  );
}
