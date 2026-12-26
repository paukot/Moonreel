// SPDX-License-Identifier: GPL-3.0-or-later
// What an import of ani-cli's history would do, before it does it: nothing of it is taken
// without being shown (docs/07, ani-cli history).
import { useMutation, useQuery } from '@tanstack/react-query';
import i18next from 'i18next';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnicliImport } from '../../api/bindings/AnicliImport';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { LoadError } from '../../components/LoadError';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { showToast } from '../../components/ui/toasts';
import { useFocusAfter } from '../../components/useHeldFocus';
import { useHeldError } from '../../components/useHeldError';
import { Waiting } from '../../components/Waiting';
import { listed } from './listed';

/** A history holds a few hundred lines. A file of something else must not freeze the page. */
const LINES_SHOWN = 50;

// Named in full, so that the check of the translation files finds them.
const REASONS = {
  legacy_id: 'anicli.reason.legacy_id',
  episode: 'anicli.reason.episode',
  malformed: 'anicli.reason.malformed',
} as const;

function Preview({ preview }: { preview: AnicliImport }) {
  const { t } = useTranslation('settings');
  const { file, found, shows, added, updated, unchanged, episodes, skipped } = preview;
  if (!found) return <p>{t('anicli.missing', { file })}</p>;
  if (!shows && !skipped.length) return <p>{t('anicli.empty', { file })}</p>;
  const more = skipped.length - LINES_SHOWN;

  return (
    <div className="flex flex-col gap-3">
      <p>{t('anicli.found', { count: shows, file })}</p>
      {added || updated || episodes ? (
        <ul className="list-disc pl-5">
          {added > 0 && <li>{t('anicli.added', { count: added })}</li>}
          {updated > 0 && <li>{t('anicli.updated', { count: updated })}</li>}
          {unchanged > 0 && <li>{t('anicli.unchanged', { count: unchanged })}</li>}
          {episodes > 0 && <li>{t('anicli.episodes', { count: episodes })}</li>}
        </ul>
      ) : (
        shows > 0 && <p>{t('anicli.nothing')}</p>
      )}
      {skipped.length > 0 && (
        <div className="flex flex-col gap-1">
          <p>{t('anicli.skipped', { count: skipped.length })}</p>
          <ul className="list-disc pl-5 text-text-secondary">
            {skipped.slice(0, LINES_SHOWN).map(({ title, reason }, at) => (
              // The lines have nothing else to tell them apart, and never move.
              <li key={at}>
                <span className="line-clamp-2">{t('anicli.line', { title, reason: t(REASONS[reason]) })}</span>
              </li>
            ))}
          </ul>
          {more > 0 && <p className="text-text-secondary">{t('anicli.more', { count: more })}</p>}
        </div>
      )}
    </div>
  );
}

export function AnicliImportDialog() {
  const { t } = useTranslation(['settings', 'common']);
  const [open, setOpen] = useState(false);
  const preview = useQuery({
    queryKey: ['history_import_anicli'],
    queryFn: () => commands.history_import_anicli(true),
    enabled: open,
    // Read anew each time: the file is another program's.
    gcTime: 0,
  });
  const error = useHeldError(preview);
  const closing = useRef<HTMLButtonElement>(null);
  // Retry goes away with its box once the file could be read.
  const holding = useFocusAfter(() => closing.current);
  const commit = useMutation({
    mutationFn: () => commands.history_import_anicli(false),
    onSuccess: ({ added, updated, episodes }) => {
      setOpen(false);
      const parts = [
        added && i18next.t('settings:library.import.shows', { count: added }),
        updated && i18next.t('settings:library.import.updated', { count: updated }),
        episodes && i18next.t('settings:library.import.episodes', { count: episodes }),
      ].filter((part) => part !== 0);
      showToast({
        level: 'success',
        title: i18next.t('settings:anicli.done_title'),
        message: parts.length
          ? i18next.t('settings:library.import.summary', { parts: listed(parts) })
          : i18next.t('settings:anicli.nothing'),
      });
    },
  });
  const shows = preview.data ? preview.data.added + preview.data.updated : 0;

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        // Not what failed the time before.
        if (next) commit.reset();
      }}
      trigger={<Button>{t('library.anicli.open')}</Button>}
      title={t('anicli.title')}
      busy={commit.isPending}
      actions={
        <>
          {commit.error && (
            <p role="alert" className="w-full text-danger">
              {errorText(toIpcError(commit.error)).body}
            </p>
          )}
          <DialogClose render={<Button ref={closing} disabled={commit.isPending} />}>
            {shows ? t('common:cancel') : t('common:close')}
          </DialogClose>
          {shows > 0 && (
            <Button variant="primary" loading={commit.isPending} onClick={() => commit.mutate()}>
              {t('anicli.confirm', { count: shows })}
            </Button>
          )}
        </>
      }
    >
      <div {...holding}>
        {error ? (
          <LoadError error={error} busy={preview.isFetching} onAction={() => void preview.refetch()} />
        ) : preview.data ? (
          <Preview preview={preview.data} />
        ) : (
          <Waiting on="computer">
            <p className="text-text-muted">{t('anicli.reading')}</p>
          </Waiting>
        )}
      </div>
    </Dialog>
  );
}
