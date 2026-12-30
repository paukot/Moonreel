// SPDX-License-Identifier: GPL-3.0-or-later
// What is done with several shows of a list at once (docs/02, My List).
import { ChevronDown, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Button } from '../../components/ui/Button';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { showToast } from '../../components/ui/toasts';
import { LIST_STATUSES } from '../../features/show/facts';

export function SelectBar({
  chosen,
  from,
  all,
  onAll,
  onNone,
  onDone,
}: {
  chosen: readonly AnilistId[];
  /** The list they are on. A collection has shows of every list. */
  from?: LibraryStatus;
  /** Whether every show that is drawn is chosen. */
  all: boolean;
  onAll: () => void;
  onNone: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation(['library', 'common']);
  const count = chosen.length;
  const move = async (status: LibraryStatus) => {
    try {
      await commands.library_set_statuses([...chosen], status);
      onDone();
    } catch (error) {
      const { title, body } = errorText(toIpcError(error));
      showToast({ level: 'danger', title, message: body });
    }
  };
  return (
    <div
      role="group"
      aria-label={t('select.bar')}
      className="sticky bottom-4 z-10 flex flex-wrap items-center gap-2 rounded-xl bg-surface-4 p-3 shadow-raised light:border light:border-border"
    >
      <p role="status" className="me-auto px-2 text-label">
        {t('select.count', { count })}
      </p>
      <Button variant="ghost" onClick={all ? onNone : onAll}>
        {t(all ? 'select.none' : 'select.all')}
      </Button>
      <Menu
        trigger={
          <Button disabled={count === 0}>
            {t('select.move')}
            <ChevronDown />
          </Button>
        }
      >
        {(Object.keys(LIST_STATUSES) as LibraryStatus[])
          .filter((status) => status !== from)
          .map((status) => (
            <MenuItem key={status} onClick={() => void move(status)}>
              {t(LIST_STATUSES[status])}
            </MenuItem>
          ))}
      </Menu>
      <ConfirmDialog
        trigger={
          <Button disabled={count === 0} icon={<Trash2 />}>
            {t('common:remove')}
          </Button>
        }
        title={t('select.remove_title', { count })}
        confirm={t('common:remove')}
        danger
        run={() => commands.library_remove_many([...chosen])}
        done={t('select.removed', { count })}
        onDone={onDone}
      >
        {t('select.remove_body')}
      </ConfirmDialog>
      <Button variant="primary" onClick={onDone}>
        {t('select.done')}
      </Button>
    </div>
  );
}
