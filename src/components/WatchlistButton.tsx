// SPDX-License-Identifier: GPL-3.0-or-later
// Keeps a show on a list: the status is on the button, its menu changes it (docs/02, Show
// page).
import { Bookmark, ChevronDown, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryState } from '../api/bindings/LibraryState';
import type { LibraryStatus } from '../api/bindings/LibraryStatus';
import { Button } from './ui/Button';
import { Checkbox } from './ui/Checkbox';
import { Dialog, DialogClose } from './ui/Dialog';
import { Menu, MenuItem, MenuRadioGroup, MenuRadioItem } from './ui/Menu';
import { Spinner } from './ui/Spinner';

const STATUSES = {
  watching: 'common:list_status.watching',
  planning: 'common:list_status.planning',
  completed: 'common:list_status.completed',
  paused: 'common:list_status.paused',
  dropped: 'common:list_status.dropped',
} as const satisfies Record<LibraryStatus, string>;

export function WatchlistButton({
  title,
  entry,
  busy,
  onStatus,
  onRemove,
}: {
  /** The show's title, named when it is asked whether to remove it. */
  title: string;
  /** Null for a show that is on no list. */
  entry: LibraryState | null;
  /** While the show is being identified, before it can be kept. */
  busy?: boolean;
  onStatus: (status: LibraryStatus) => void;
  onRemove: (forgetProgress: boolean) => void;
}) {
  const { t } = useTranslation(['show', 'common']);
  const [removing, setRemoving] = useState(false);
  const [forget, setForget] = useState(false);

  return (
    <>
      <Menu
        trigger={
          // Not `loading`, which would hide what is being waited for.
          <Button aria-busy={busy || undefined} icon={busy ? <Spinner /> : entry ? <Bookmark /> : <Plus />}>
            {busy ? t('watchlist.identifying') : entry ? t(STATUSES[entry.status]) : t('watchlist.add')}
            <ChevronDown />
          </Button>
        }
      >
        <MenuRadioGroup
          aria-label={t('watchlist.status')}
          value={entry?.status ?? null}
          onValueChange={(next) => onStatus(next as LibraryStatus)}
        >
          {(Object.keys(STATUSES) as LibraryStatus[]).map((status) => (
            <MenuRadioItem key={status} value={status}>
              {t(STATUSES[status])}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        {entry && (
          <MenuItem
            icon={<Trash2 />}
            onClick={() => {
              setForget(false);
              setRemoving(true);
            }}
          >
            {t('watchlist.remove')}
          </MenuItem>
        )}
      </Menu>
      <Dialog
        open={removing}
        onOpenChange={setRemoving}
        title={t('watchlist.remove_title')}
        actions={
          <>
            <DialogClose render={<Button />}>{t('common:cancel')}</DialogClose>
            <Button
              variant="danger"
              onClick={() => {
                setRemoving(false);
                onRemove(forget);
              }}
            >
              {t('watchlist.remove')}
            </Button>
          </>
        }
      >
        <p>{t('watchlist.remove_body', { title })}</p>
        <Checkbox label={t('watchlist.forget')} checked={forget} onChange={setForget} />
      </Dialog>
    </>
  );
}
