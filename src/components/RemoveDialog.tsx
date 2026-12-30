// SPDX-License-Identifier: GPL-3.0-or-later
// Asks before a show is taken off the watchlist (docs/07, Rules the schema cannot express).
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import type { RemoveOptions } from '../api/bindings/RemoveOptions';
import { titleLang } from '../features/show/facts';
import { TRACKER_NAMES } from '../features/trackers/names';
import { trackerAccountsQuery } from '../features/trackers/queries';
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
  onRemove: (options: RemoveOptions) => void;
  returnFocus?: DialogProps['returnFocus'];
}) {
  const { t, i18n } = useTranslation(['show', 'common', 'nav']);
  const accounts = useQuery({ ...trackerAccountsQuery, enabled: open }).data ?? [];
  const [forget, setForget] = useState(false);
  const [everywhere, setEverywhere] = useState(false);
  // Asked anew each time: ticks that were thought better of are not kept.
  const [was, setWas] = useState(open);
  if (open !== was) {
    setWas(open);
    if (open) {
      setForget(false);
      setEverywhere(false);
    }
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
              onRemove({ forget_progress: forget, also_on_trackers: everywhere });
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
        {accounts.length > 0 && (
          <Checkbox
            label={t('watchlist.forget_trackers', {
              services: new Intl.ListFormat(i18n.language).format(
                accounts.map(({ tracker }) => t(TRACKER_NAMES[tracker])),
              ),
            })}
            checked={everywhere}
            onChange={setEverywhere}
          />
        )}
      </div>
    </Dialog>
  );
}
