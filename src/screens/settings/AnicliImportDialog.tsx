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
import { titleLang } from '../../features/show/facts';
import { listed } from './listed';

/** A history holds a few hundred lines. A file of something else must not freeze the page. */
const LINES_SHOWN = 50;

// Named in full, so that the check of the translation files finds them.
const REASONS = {
  legacy_id: 'anicli.reason.legacy_id',
  episode: 'anicli.reason.episode',
  malformed: 'anicli.reason.malformed',
} as const;

/** What was read, in a sentence or two. A screen reader is told this much. */
function Headline({ preview: { file, found, shows, added, updated, episodes, skipped } }: { preview: AnicliImport }) {
  const { t } = useTranslation('settings');
  if (!found) return <p>{t('anicli.missing', { file })}</p>;
  if (!shows && !skipped.length) return <p>{t('anicli.empty', { file })}</p>;

  return (
    <>
      <p>{t('anicli.found', { count: shows, file })}</p>
      {shows > 0 && !added && !updated && !episodes && <p>{t('anicli.nothing', { count: shows })}</p>}
    </>
  );
}

export function Details({ preview: { added, updated, unchanged, episodes, skipped } }: { preview: AnicliImport }) {
  const { t } = useTranslation('settings');
  const more = skipped.length - LINES_SHOWN;

  return (
    <div className="mt-3 flex flex-col gap-3 empty:hidden">
      {(added > 0 || updated > 0 || episodes > 0) && (
        <ul className="list-disc ps-5">
          {added > 0 && <li>{t('anicli.added', { count: added })}</li>}
          {updated > 0 && <li>{t('anicli.updated', { count: updated })}</li>}
          {unchanged > 0 && <li>{t('anicli.unchanged', { count: unchanged })}</li>}
          {episodes > 0 && <li>{t('anicli.episodes', { count: episodes })}</li>}
        </ul>
      )}
      {skipped.length > 0 && (
        <div className="flex flex-col gap-1">
          <p>{t('anicli.skipped', { count: skipped.length })}</p>
          <ul className="list-disc ps-5 text-text-secondary">
            {skipped.slice(0, LINES_SHOWN).map(({ title, reason }, at) => (
              // The lines have nothing else to tell them apart, and never move.
              <li key={at}>
                <span lang={titleLang(title)} className="line-clamp-2">
                  {title}
                </span>
                <span className="block text-text-muted">{t(REASONS[reason])}</span>
              </li>
            ))}
          </ul>
          {more > 0 && <p className="text-text-secondary">{t('anicli.more', { count: more })}</p>}
        </div>
      )}
    </div>
  );
}

/** What the import did, which is not what was shown if the file has changed since. */
function toastOf({
  file,
  found,
  shows,
  added,
  updated,
  episodes,
  skipped,
}: AnicliImport): Parameters<typeof showToast>[0] {
  const parts = [
    added && i18next.t('settings:library.import.shows', { count: added }),
    updated && i18next.t('settings:library.import.updated', { count: updated }),
    episodes && i18next.t('settings:library.import.episodes', { count: episodes }),
  ].filter((part) => part !== 0);
  const done = (message: string) => ({
    level: 'success' as const,
    title: i18next.t('settings:anicli.done_title'),
    message,
  });
  const nothing = (message: string) => ({
    level: 'info' as const,
    title: i18next.t('settings:anicli.none_title'),
    message,
  });

  if (parts.length) return done(i18next.t('settings:library.import.summary', { parts: listed(parts) }));
  if (!found) return nothing(i18next.t('settings:anicli.missing', { file }));
  if (shows) return done(i18next.t('settings:anicli.nothing', { count: shows }));
  return nothing(
    skipped.length ? i18next.t('settings:anicli.unusable', { file }) : i18next.t('settings:anicli.empty', { file }),
  );
}

export function AnicliImportDialog() {
  const { t } = useTranslation(['settings', 'common']);
  const [open, setOpen] = useState(false);
  const [opening, setOpening] = useState(0);
  const preview = useQuery({
    // Read anew at each opening: the file is another program's, and no earlier answer is offered.
    queryKey: ['history_import_anicli', opening],
    queryFn: () => commands.history_import_anicli(true),
    enabled: open,
    gcTime: 0,
  });
  // An opening is its own reading: what failed at another says nothing about it.
  const error = useHeldError(preview, String(opening));
  const closing = useRef<HTMLButtonElement>(null);
  // Retry goes away with its box once the file could be read.
  const holding = useFocusAfter(() => closing.current);
  const commit = useMutation({
    mutationFn: () => commands.history_import_anicli(false),
    onSuccess: (done) => {
      setOpen(false);
      showToast(toastOf(done));
    },
  });
  const read = error ? undefined : preview.data;
  const shows = read ? read.added + read.updated : 0;

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        // Not what was read, or what failed, the time before.
        if (next) {
          setOpening((count) => count + 1);
          commit.reset();
        }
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
        {/* There from the start, so that what comes into it is announced. */}
        <div role="status" className="flex flex-col gap-3">
          {read ? <Headline preview={read} /> : !error && <p className="text-text-muted">{t('anicli.reading')}</p>}
        </div>
        {error && <LoadError error={error} busy={preview.isFetching} onAction={() => void preview.refetch()} />}
        {read && <Details preview={read} />}
      </div>
    </Dialog>
  );
}
