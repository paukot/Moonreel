// SPDX-License-Identifier: GPL-3.0-or-later
// The queue: what is downloading, what waits, and what has ended (docs/02, Downloads).
import { useQuery } from '@tanstack/react-query';
import { useCallback, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { CommandError } from '../../api/bindings/CommandError';
import { errorText } from '../../app/errorText';
import { focusSearch } from '../../app/search';
import { InstallCommand } from '../../components/InstallCommand';
import { LoadError } from '../../components/LoadError';
import { useHeldError } from '../../components/useHeldError';
import { VirtualRows } from '../../components/VirtualRows';
import { Waiting } from '../../components/Waiting';
import { useFocusAfter } from '../../components/useHeldFocus';
import { Banner } from '../../components/ui/Banner';
import { Button } from '../../components/ui/Button';
import { Dialog, DialogClose } from '../../components/ui/Dialog';
import { EmptyState } from '../../components/ui/EmptyState';
import { Skeleton } from '../../components/ui/Skeleton';
import { useQueueCommand } from '../../features/downloads/commands';
import { downloadsQuery, toolsQuery } from '../../features/downloads/queries';
import { useReorder } from '../../features/downloads/reorder';
import { jobTitle } from '../../features/downloads/words';
import { byteSize } from '../../features/units';
import { DownloadRow, type Question } from './DownloadRow';
import { focusBack, placeOf } from './rowFocus';

/** A first guess of a row: two lines. */
const ROW = 72;

/** Why the queue stopped by itself. */
function Stopped({ error }: { error: CommandError }) {
  const { t } = useTranslation(['downloads', 'errors']);
  const send = useQueueCommand();
  const { free, needed } = error.params ?? {};
  let words;
  if (error.code.startsWith('engine.')) words = t('queue.stopped', { reason: errorText(error).body });
  else if (error.code === 'downloads.disk_full' && free !== undefined && needed !== undefined) {
    words = t('queue.disk_full', { free: byteSize(Number(free)), needed: byteSize(Number(needed)) });
  } else if (error.code === 'downloads.disk_full') words = errorText(error).body;
  else words = t('queue.paused_for', { reason: errorText(error).body });

  return (
    <Banner
      level="warning"
      action={
        <>
          {error.code === 'downloads.disk_full' && (
            <Link to="/settings/downloads" className="text-label text-accent underline">
              {t('queue.open_settings')}
            </Link>
          )}
          <Button variant="primary" onClick={() => send('all', 'resume')}>
            {t('queue.resume')}
          </Button>
        </>
      }
    >
      {words}
    </Banner>
  );
}

/** No download can start without the tools. */
function ToolsMissing() {
  const { t } = useTranslation(['downloads', 'errors']);
  const missing = useQuery(toolsQuery).data;
  const [installing, setInstalling] = useState(false);
  if (!missing) return null;
  const { command, family } = missing.params ?? {};

  return (
    <div className="flex flex-col items-start gap-2 rounded-md bg-surface-2 p-4 wrap-anywhere">
      <p>{errorText(missing).body}</p>
      {command !== undefined && (
        <Button aria-expanded={installing} onClick={() => setInstalling(!installing)}>
          {t('action.install')}
        </Button>
      )}
      {installing && command !== undefined && <InstallCommand command={String(command)} family={family} />}
    </div>
  );
}

/** What a question about this job is asked with. */
const askerOf = ({ kind, job }: Question) => `[data-job="${job.id}"] [data-ask="${kind}"]`;

export function QueueTab() {
  const { t } = useTranslation(['downloads', 'common', 'nav', 'show']);
  const queries = useQuery({ ...downloadsQuery, select: (list) => list.queue });
  const queue = queries.data;
  const error = useHeldError(queries);
  const send = useQueueCommand();
  const reorder = useReorder();
  // A row that was moved off the view comes back into it.
  const followed = useRef<number>(undefined);
  const move = useCallback(
    (id: number, to: (from: number) => number) => {
      followed.current = id;
      reorder(id, to);
    },
    [reorder],
  );
  useLayoutEffect(() => {
    if (followed.current === undefined) return;
    document.querySelector(`[data-job="${followed.current}"]`)?.scrollIntoView?.({ block: 'nearest' });
    followed.current = undefined;
  }, [queue?.order]);
  // The banner goes with its [Resume], and the toolbar with the last job. The focus goes to what
  // pauses the queue, and to the screen's heading where the queue is empty.
  const toggle = useRef<HTMLButtonElement>(null);
  const holding = useFocusAfter(() => toggle.current ?? document.querySelector<HTMLElement>('h1'));
  const [asked, setAsked] = useState<Question>();
  // The question stays what it was while its dialog goes.
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState(1);
  const ask = useCallback((question: Question) => {
    setPlace(placeOf(askerOf(question)));
    setAsked(question);
    setOpen(true);
  }, []);

  if (error && !queue) {
    return <LoadError error={error} busy={queries.isFetching} onAction={() => void queries.refetch()} />;
  }
  if (!queue) {
    return (
      <Waiting on="computer">
        <div className="flex flex-col gap-2">
          {Array.from({ length: 5 }, (_, at) => (
            <Skeleton key={at} className="h-16 w-full" />
          ))}
        </div>
      </Waiting>
    );
  }

  const answer = () => {
    setOpen(false);
    if (asked) send({ job: asked.job.id }, asked.kind);
  };

  return (
    <div className="flex flex-col gap-4" {...holding}>
      {queue.paused_by && <Stopped error={queue.paused_by} />}
      <ToolsMissing />
      {queue.order.length === 0 ? (
        <EmptyState
          message={t('queue_empty')}
          action={
            <Button variant="primary" onClick={() => focusSearch()}>
              {t('common:search_for_show')}
            </Button>
          }
        />
      ) : (
        <>
          <div className="flex flex-wrap justify-end gap-2">
            <Button ref={toggle} onClick={() => send('all', queue.paused ? 'resume' : 'pause')}>
              {t(queue.paused ? 'queue.resume_all' : 'queue.pause_all')}
            </Button>
            <Button
              disabled={queue.completed === 0}
              focusableWhenDisabled
              onClick={() => send('all', 'clear_finished')}
            >
              {t('queue.clear_finished')}
            </Button>
          </div>
          <p id="downloads-move-hint" className="sr-only">
            {t('queue.move_hint')}
          </p>
          <VirtualRows label={t('queue.label')} items={queue.order} keyOf={String} rowHeight={ROW} gap={8}>
            {(id) => <DownloadRow id={id} onAsk={ask} onMove={move} />}
          </VirtualRows>
        </>
      )}
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={t(asked?.kind === 'replace' ? 'replace_dialog.title' : 'cancel_dialog.title')}
        returnFocus={() => (asked ? focusBack(askerOf(asked), place) : null)}
        actions={
          <>
            <DialogClose render={<Button />}>
              {t(asked?.kind === 'replace' ? 'common:cancel' : 'cancel_dialog.keep')}
            </DialogClose>
            <Button variant="danger" onClick={answer}>
              {t(asked?.kind === 'replace' ? 'action.replace' : 'cancel_dialog.cancel')}
            </Button>
          </>
        }
      >
        {asked?.kind === 'replace' ? (
          <p>{t('replace_dialog.body')}</p>
        ) : (
          asked && <p>{t('cancel_dialog.body', { title: jobTitle(asked.job.title), episode: asked.job.episode })}</p>
        )}
      </Dialog>
    </div>
  );
}
