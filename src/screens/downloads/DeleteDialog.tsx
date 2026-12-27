// SPDX-License-Identifier: GPL-3.0-or-later
// Asks before files go to the trash, and again before the ones it cannot take are deleted for
// good (docs/10, Downloads). One dialog whose words change, not one over another.
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { DownloadedFile } from '../../api/bindings/DownloadedFile';
import { commands } from '../../api/commands';
import { toIpcError, type IpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { byteSize } from '../../features/units';

export interface Deletion {
  show: number;
  title: string;
  files: DownloadedFile[];
  /** Asked from the show's menu, for all of them. */
  all: boolean;
}

// The failures after which the file is still where it was. Any other may have come once it was gone.
const NOT_TAKEN = new Set(['downloads.permission_denied', 'storage.newer_schema']);

/** The files the trash did not take, and by code those that failed for another reason. */
async function remove(files: readonly DownloadedFile[], permanently: boolean) {
  const refused: DownloadedFile[] = [];
  const failed = new Map<string, { error: IpcError; count: number }>();
  for (const file of files) {
    try {
      await commands.downloads_delete_file(file.id, permanently);
    } catch (thrown) {
      const error = toIpcError(thrown);
      if (error.code === 'downloads.trash_unavailable') refused.push(file);
      else failed.set(error.code, { error, count: (failed.get(error.code)?.count ?? 0) + 1 });
    }
  }
  return { refused, failed: [...failed.values()] };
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
  const { t } = useTranslation(['downloads', 'common', 'show']);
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
  const named = { title: asked.title, episode: one.episode, version: t(`show:${one.mode}`), size };
  let title;
  let body;
  if (refused) {
    title = t('delete.forever_title');
    body = t('delete.forever_body', { ...named, count: files.length });
  } else if (asked.all) {
    title = t('delete.all_title');
    body = t('delete.all_body', { count: files.length, title: asked.title, size });
  } else {
    title = t('delete.one_title');
    body = t('delete.one_body', named);
  }

  const press = async () => {
    setBusy(true);
    const left = await remove(files, refused !== undefined);
    setBusy(false);
    // One toast for each reason, however many files have it.
    for (const { error, count } of left.failed) {
      const { title, body: reason } = errorText(error);
      const message = NOT_TAKEN.has(error.code) ? t('delete.stayed', { count, reason }) : reason;
      showToast({ level: 'danger', title, message });
    }
    if (left.refused.length) setRefused(left.refused);
    else onOpenChange(false);
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      busy={busy}
      returnFocus={returnFocus}
      // Each question has buttons of its own, so that what answered one cannot answer the next.
      actions={
        refused ? (
          <>
            {/* At the other end from where the button was that brought this question. */}
            <Button key="forever" variant="danger" className="me-auto" loading={busy} onClick={() => void press()}>
              {t('delete.forever')}
            </Button>
            <DialogClose
              key="keep"
              render={
                // The one that changes nothing has the focus, and a key still held does not press it.
                <Button autoFocus disabled={busy} onKeyDown={(event) => event.repeat && event.preventDefault()} />
              }
            >
              {t('common:cancel')}
            </DialogClose>
          </>
        ) : (
          <>
            <DialogClose key="cancel" render={<Button disabled={busy} />}>
              {t('common:cancel')}
            </DialogClose>
            <Button key="trash" variant="danger" loading={busy} onClick={() => void press()}>
              {t('delete.trash')}
            </Button>
          </>
        )
      }
    >
      <p>{body}</p>
    </Dialog>
  );
}
