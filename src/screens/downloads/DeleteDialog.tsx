// SPDX-License-Identifier: GPL-3.0-or-later
// Asks before files go to the trash, and again before the ones it cannot take are deleted for
// good (docs/10, Downloads). One dialog whose words change, not one over another.
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { toastFailure } from '../../features/downloads/commands';
import { byteSize } from '../../features/units';

export interface Deletion {
  title: string;
  files: DownloadedFile[];
  /** Asked from the show's menu, for all of them. */
  all: boolean;
}

/** Those the trash did not take. A file that fails for another reason is said in a toast. */
async function remove(files: readonly DownloadedFile[], permanently: boolean): Promise<DownloadedFile[]> {
  const refused = [];
  for (const file of files) {
    try {
      await commands.downloads_delete_file(file.id, permanently);
    } catch (error) {
      if (toIpcError(error).code === 'downloads.trash_unavailable') refused.push(file);
      else toastFailure(error);
    }
  }
  return refused;
}

export function DeleteDialog({
  asked,
  open,
  onOpenChange,
  returnFocus,
}: {
  asked: Deletion | undefined;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  returnFocus: () => HTMLElement | null;
}) {
  const { t } = useTranslation(['downloads', 'common']);
  const [busy, setBusy] = useState(false);
  // What the trash did not take, once it has been tried.
  const [refused, setRefused] = useState<DownloadedFile[]>();
  const [was, setWas] = useState(asked);
  if (asked !== was) {
    setWas(asked);
    setRefused(undefined);
  }
  if (!asked) return null;

  const files = refused ?? asked.files;
  const size = byteSize(files.reduce((sum, file) => sum + file.size_bytes, 0));
  const one = files[0]!;
  let title;
  let body;
  if (refused) {
    title = t('delete.forever_title');
    body = t('delete.forever_body', { count: files.length, title: asked.title, size });
  } else if (asked.all) {
    title = t('delete.all_title');
    body = t('delete.all_body', { count: files.length, title: asked.title, size });
  } else {
    title = t('delete.one_title');
    body = t('delete.one_body', { title: asked.title, episode: one.episode, size });
  }

  const press = async () => {
    setBusy(true);
    const left = await remove(files, refused !== undefined);
    setBusy(false);
    if (left.length) setRefused(left);
    else onOpenChange(false);
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      busy={busy}
      returnFocus={returnFocus}
      actions={
        <>
          <DialogClose render={<Button disabled={busy} />}>{t('common:cancel')}</DialogClose>
          <Button variant="danger" loading={busy} onClick={() => void press()}>
            {t(refused ? 'delete.forever' : 'delete.trash')}
          </Button>
        </>
      }
    >
      <p>{body}</p>
    </Dialog>
  );
}
