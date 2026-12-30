// SPDX-License-Identifier: GPL-3.0-or-later
// Keeps a show on a list: the status is on the button, its menu changes it (docs/02, Show
// page).
import { Bookmark, ChevronDown, Plus, Star, Trash2 } from 'lucide-react';
import { useState, type Ref } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryState } from '../api/bindings/LibraryState';
import type { LibraryStatus } from '../api/bindings/LibraryStatus';
import { LIST_STATUSES } from '../features/show/facts';
import { RemoveDialog } from './RemoveDialog';
import { Button } from './ui/Button';
import { Menu, MenuItem, MenuRadioGroup, MenuRadioItem } from './ui/Menu';

/** The lists a show can be on, as the entries of a menu. */
export function ListStatuses({
  status: current,
  onStatus,
}: {
  /** Null for a show that is on none. */
  status: LibraryStatus | null;
  onStatus: (status: LibraryStatus) => void;
}) {
  const { t } = useTranslation(['show', 'common']);
  return (
    <MenuRadioGroup
      aria-label={t('watchlist.status')}
      value={current}
      onValueChange={(next) => onStatus(next as LibraryStatus)}
    >
      {(Object.keys(LIST_STATUSES) as LibraryStatus[]).map((status) => (
        <MenuRadioItem key={status} value={status}>
          {t(LIST_STATUSES[status])}
        </MenuRadioItem>
      ))}
    </MenuRadioGroup>
  );
}

export function WatchlistButton({
  title,
  entry,
  onStatus,
  onRemove,
  onScore,
  ref,
}: {
  /** The show's title, named when it is asked whether to remove it. */
  title: string;
  /** Null for a show that is on no list. */
  entry: Pick<LibraryState, 'status'> | null;
  onStatus: (status: LibraryStatus) => void;
  onRemove: (forgetProgress: boolean) => void;
  /** Opens "Score and dates". */
  onScore?: () => void;
  /** The button, for the focus to come back to. */
  ref?: Ref<HTMLButtonElement>;
}) {
  const { t } = useTranslation(['show', 'library', 'common']);
  const [removing, setRemoving] = useState(false);

  return (
    <>
      <Menu
        trigger={
          <Button ref={ref} icon={entry ? <Bookmark /> : <Plus />}>
            {entry ? t(LIST_STATUSES[entry.status]) : t('watchlist.add')}
            <ChevronDown />
          </Button>
        }
      >
        <ListStatuses status={entry?.status ?? null} onStatus={onStatus} />
        {entry && (
          <>
            {onScore && (
              <MenuItem icon={<Star />} onClick={onScore}>
                {t('library:menu.score')}
              </MenuItem>
            )}
            <MenuItem icon={<Trash2 />} onClick={() => setRemoving(true)}>
              {t('watchlist.remove')}
            </MenuItem>
          </>
        )}
      </Menu>
      <RemoveDialog title={title} open={removing} onOpenChange={setRemoving} onRemove={onRemove} />
    </>
  );
}
