// SPDX-License-Identifier: GPL-3.0-or-later
// One job of the queue: what it is, how far it has come, and what can be done about it now.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CircleAlert, CircleCheck, Clock, Ellipsis, Pause, Play, TriangleAlert, X } from 'lucide-react';
import { memo, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useNavigate } from 'react-router';
import type { DownloadJob } from '../../api/bindings/DownloadJob';
import { commands } from '../../api/commands';
import { errorText } from '../../app/errorText';
import { settingsQuery } from '../../app/queries';
import { InstallCommand } from '../../components/InstallCommand';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { IconButton } from '../../components/ui/IconButton';
import { Menu, MenuItem } from '../../components/ui/Menu';
import { ProgressBar } from '../../components/ui/ProgressBar';
import { Spinner } from '../../components/ui/Spinner';
import { useFocusAfter } from '../../components/useHeldFocus';
import { toastFailure, useQueueCommand } from '../../features/downloads/commands';
import { downloadedFilesQuery, downloadsQuery, toolsQuery } from '../../features/downloads/queries';
import { qualityName } from '../../features/downloads/words';
import { play } from '../../features/player/play';
import { titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';
import { shortDuration, useTimeUntil } from '../../features/time';
import { byteRate, byteSize, percent } from '../../features/units';
import { DragHandle } from './DragHandle';
import { placeFor } from './drop';

export type Question = { kind: 'cancel' | 'replace'; job: DownloadJob };

const ACTIVE = new Set(['resolving', 'downloading', 'finishing']);

/** How far a job has come, in words and figures. */
function Standing({ job }: { job: DownloadJob }) {
  const { t } = useTranslation(['downloads', 'errors']);
  const { state, retry_at, progress, fragments_done, fragments_total, received_bytes, speed_bps, eta_seconds } = job;
  // A paused queue tries nothing, whatever time a job had been given.
  const held = useQuery({ ...downloadsQuery, select: (list) => list.queue.paused }).data;
  const next = useTimeUntil(held ? null : retry_at);

  if (state === 'downloading') {
    let share;
    if (progress !== null) share = percent(progress);
    else if (fragments_done !== null && fragments_total !== null) {
      share = t('row.fragment', { done: fragments_done, total: fragments_total });
    } else share = t('row.received', { size: byteSize(received_bytes) });
    return (
      <p className="flex flex-wrap gap-x-4 text-numeric">
        <span>{share}</span>
        {speed_bps !== null && <span>{byteRate(speed_bps)}</span>}
        {eta_seconds !== null && <span>{t('row.left', { time: shortDuration(eta_seconds) })}</span>}
      </p>
    );
  }
  if (state === 'failed') {
    const error = job.error && errorText(job.error);
    const { found_s, expected_s } = job.error?.params ?? {};
    return (
      <div className="flex items-start gap-2">
        <CircleAlert className="mt-0.5 size-4 shrink-0 text-danger" />
        <div className="min-w-0">
          <p>
            {found_s !== undefined && expected_s !== undefined
              ? t('row.too_short', {
                  found: shortDuration(Number(found_s)),
                  expected: shortDuration(Number(expected_s)),
                })
              : error?.body}
          </p>
          {error?.code && <p className="text-caption text-text-muted">{error.code}</p>}
        </div>
      </div>
    );
  }

  const plain = {
    queued: () => ({ Icon: Clock, words: next === null ? t('row.waiting') : t('row.retry_at', { when: next }) }),
    resolving: () => ({ Icon: Spinner, words: t('row.resolving') }),
    finishing: () => ({ Icon: Spinner, words: t('row.finishing') }),
    paused: () => ({ Icon: Pause, words: t('row.paused') }),
    completed: () => ({ Icon: CircleCheck, words: t('row.done') }),
    cancelled: () => null,
  }[state]();
  if (!plain) return null;
  return (
    <div>
      <p className="flex items-center gap-2">
        <plain.Icon className="size-4 shrink-0" />
        {plain.words}
      </p>
      {/* Why it waits. */}
      {job.error && <p className="text-caption text-text-muted">{errorText(job.error).body}</p>}
    </div>
  );
}

/** What answers a failure, by its code (docs/10, Downloads). */
function Answers({ job, onAsk }: { job: DownloadJob; onAsk: (question: Question) => void }) {
  const { t } = useTranslation(['downloads']);
  const send = useQueueCommand();
  const client = useQueryClient();
  const [installing, setInstalling] = useState(false);
  const code = job.error?.code;
  const target = { job: job.id };
  const tools = useQuery({ ...toolsQuery, enabled: code === 'downloads.tool_missing' }).data;
  const { command, family } = tools?.params ?? {};

  const chooseFolder = () =>
    void commands.settings_choose_path('downloads.folder').then((chosen) => {
      if (chosen === null) return;
      void client.invalidateQueries({ queryKey: settingsQuery.queryKey });
      send(target, 'retry');
    }, toastFailure);

  return (
    <div className="flex flex-col items-start gap-2">
      <div className="flex flex-wrap gap-2">
        {code === 'downloads.file_exists' ? (
          <>
            <Button onClick={() => send(target, 'add_to_library')}>{t('action.add_to_library')}</Button>
            <Button data-ask="replace" onClick={() => onAsk({ kind: 'replace', job })}>
              {t('action.replace')}
            </Button>
          </>
        ) : (
          <>
            {code === 'downloads.permission_denied' && (
              <Button onClick={chooseFolder}>{t('action.choose_folder')}</Button>
            )}
            {code === 'downloads.tool_missing' && command !== undefined && (
              <Button aria-expanded={installing} onClick={() => setInstalling(!installing)}>
                {t('action.install')}
              </Button>
            )}
            <Button onClick={() => send(target, 'retry')}>{t('action.retry')}</Button>
            {code === 'downloads.output_invalid' && job.error?.params?.found_s !== undefined && (
              <Button onClick={() => send(target, 'keep')}>{t('action.keep')}</Button>
            )}
            {code === 'engine.no_sources' && job.mode === 'dub' && (
              <Button onClick={() => send(target, 'use_sub')}>{t('action.use_sub')}</Button>
            )}
            {code === 'downloads.proxy_unsupported' && (
              <Link to="/settings/general" className="self-center text-label text-accent underline">
                {t('queue.open_settings')}
              </Link>
            )}
          </>
        )}
      </div>
      {installing && command !== undefined && <InstallCommand command={String(command)} family={family} />}
    </div>
  );
}

/** Memoised, and subscribed to its own job: progress draws this row and no other. */
export const DownloadRow = memo(function DownloadRow({
  id,
  onAsk,
  onMove,
}: {
  id: number;
  onAsk: (question: Question) => void;
  onMove: (id: number, to: (from: number) => number) => void;
}) {
  const { t } = useTranslation(['downloads', 'show', 'settings', 'a11y']);
  const client = useQueryClient();
  const navigate = useNavigate();
  const send = useQueueCommand();
  const job = useQuery({ ...downloadsQuery, select: (list) => list.jobs.find((one) => one.id === id) }).data;
  const done = job?.state === 'completed';
  // The mark of a file that was kept although it is too short is with the file.
  const file = useQuery({
    ...downloadedFilesQuery(job?.anilist_id),
    enabled: done,
    select: (files) => files.find((one) => one.episode === job?.episode && one.mode === job?.mode),
  }).data;
  // A button can go with what it did, such as Retry. The row's menu has the focus then.
  const holding = useFocusAfter(() => document.querySelector<HTMLElement>(`[data-job="${id}"] [data-menu]`));
  if (!job) return null;

  const { episode, state, mode } = job;
  const title = job.title || t('show:untitled');
  const named = { title, episode };
  const show = { anilist: job.anilist_id };
  const target = { job: id };
  const pausable = state === 'queued' || ACTIVE.has(state);
  const pauseWords =
    state === 'paused'
      ? 'action.resume'
      : job.tool === 'ffmpeg' && ACTIVE.has(state)
        ? 'action.pause_restarts'
        : 'action.pause';
  const share = state === 'finishing' ? 1 : job.progress;
  const hasBar = share !== null && (ACTIVE.has(state) || state === 'paused');
  // Nothing is asked where nothing would be lost.
  const cancel = () => (job.received_bytes > 0 ? onAsk({ kind: 'cancel', job }) : send(target, 'cancel'));
  const quality = job.quality_actual ?? qualityName(job.quality);
  const step = (by: number) => onMove(id, (from) => from + by);
  const onKeyDown = (event: KeyboardEvent) => {
    const by = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
    if (!by || !event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    step(by);
  };

  const menu = (
    <>
      <MenuItem onClick={() => void navigate(showPath(show))}>{t('action.open_show')}</MenuItem>
      {done && (
        <MenuItem onClick={() => void play(client, { show, title, episode, mode }, 'saved')}>
          {t('action.play')}
        </MenuItem>
      )}
      {done && file && (
        <MenuItem onClick={() => void commands.downloads_reveal_file(file.id).catch(toastFailure)}>
          {t('action.reveal')}
        </MenuItem>
      )}
      {!done && <MenuItem onClick={() => send(target, 'move_to_top')}>{t('action.move_top')}</MenuItem>}
      <MenuItem onClick={() => step(-1)}>{t('action.move_up')}</MenuItem>
      <MenuItem onClick={() => step(1)}>{t('action.move_down')}</MenuItem>
      {pausable && <MenuItem onClick={() => send(target, 'pause')}>{t('action.menu_pause')}</MenuItem>}
      {state === 'paused' && <MenuItem onClick={() => send(target, 'resume')}>{t('action.menu_resume')}</MenuItem>}
      {!done && <MenuItem onClick={cancel}>{t('action.menu_cancel')}</MenuItem>}
    </>
  );

  return (
    <ContextMenu menu={menu}>
      <div
        data-job={id}
        {...holding}
        className="flex items-start gap-3 rounded-md bg-surface-2 p-3 wrap-anywhere"
        onKeyDown={onKeyDown}
      >
        <DragHandle label={t('action.move', named)} onDrop={(insert) => onMove(id, (from) => placeFor(from, insert))} />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <p className="flex flex-wrap items-baseline gap-x-3">
            <span lang={titleLang(title)} className="min-w-0 text-label">
              {title}
            </span>
            <span className="text-text-secondary">{t('row.episode', { episode })}</span>
            <span className="ms-auto flex gap-3 text-caption text-text-muted">
              <span>{quality}</span>
              <span>{t(mode === 'sub' ? 'show:sub' : 'show:dub')}</span>
            </span>
          </p>
          <Standing job={job} />
          {hasBar && <ProgressBar value={share} label={t('a11y:download_progress', named)} />}
          {/* The file of a row that is not done is the old one, which this download replaces. */}
          {(job.subtitle_warning || (done && file?.incomplete)) && (
            <p className="flex flex-wrap gap-2">
              {done && file?.incomplete && (
                <Badge icon={<TriangleAlert className="size-4 text-warning" />}>{t('row.incomplete')}</Badge>
              )}
              {job.subtitle_warning && (
                <Badge icon={<TriangleAlert className="size-4 text-warning" />}>
                  {t(job.subtitle_warning === 'fetch_failed' ? 'row.subtitles_missing' : 'row.subtitles_beside')}
                </Badge>
              )}
            </p>
          )}
          {state === 'failed' && <Answers job={job} onAsk={onAsk} />}
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {state === 'queued' && job.retry_at !== null && (
            <Button onClick={() => send(target, 'retry')}>{t('action.retry_now')}</Button>
          )}
          {/* One button, so that the focus stays on it when the row is paused or goes on. */}
          {(state === 'paused' || (pausable && state !== 'finishing')) && (
            <IconButton
              label={t(pauseWords, named)}
              icon={state === 'paused' ? <Play /> : <Pause />}
              onClick={() => send(target, state === 'paused' ? 'resume' : 'pause')}
            />
          )}
          {!done && <IconButton data-ask="cancel" label={t('action.cancel', named)} icon={<X />} onClick={cancel} />}
          <Menu trigger={<IconButton data-menu label={t('action.menu', named)} icon={<Ellipsis />} />}>{menu}</Menu>
        </div>
      </div>
    </ContextMenu>
  );
});
